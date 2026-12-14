//! Keeps autosaves off the player's own saves.
//!
//! ViceSave can't ask the game which file a save number writes, so it watches the game's save folder instead:
//!
//! - Every save is bracketed by a snapshot of the folder (size and content hash of each file). The files that
//!   changed are the ones that save wrote.
//! - A key save (the player pressed the save key) claims the files it wrote for its op. That is how an op is
//!   "learned". A file that changes for two different ops is shared (an index, say) and belongs to no op.
//! - An autosave only goes to an op that is learned, whose files are all still exactly as ViceSave left them
//!   (or gone). If the player has saved over one, that op is retired: it is the player's now, for good.
//! - Before any save, every file ViceSave doesn't own is copied to `guard\`. If an autosave still changes a
//!   file ViceSave doesn't own, autosave halts for good (until `autosave_halted` is removed from state.txt)
//!   and that copy is kept as `guard-<time>\`.
//! - With no save folder set, autosave never runs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Size and content hash of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub size: u64,
    pub hash: u64,
}

/// Relative path (with `/`) -> stamp, for every file under the save folder.
pub type Snapshot = BTreeMap<String, Stamp>;

/// Files above this size are not save files; they are left out of snapshots.
const MAX_FILE: u64 = 512 << 20;
const MAX_FILES: usize = 4000;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn snapshot(dir: &Path) -> io::Result<Snapshot> {
    let mut out = Snapshot::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)? {
            let e = e?;
            let t = e.file_type()?;
            let p = e.path();
            if t.is_dir() {
                stack.push(p);
            } else if t.is_file() && e.metadata()?.len() <= MAX_FILE {
                if out.len() >= MAX_FILES {
                    return Err(io::Error::other("more than 4000 files: is save_dir the right folder?"));
                }
                let bytes = fs::read(&p)?;
                let rel = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                out.insert(rel, Stamp { size: bytes.len() as u64, hash: fnv1a(&bytes) });
            }
        }
    }
    Ok(out)
}

/// Copies `files` from `from` into a fresh `to` (replacing it whole).
fn copy_set(from: &Path, files: &[&String], to: &Path) -> io::Result<()> {
    let tmp = to.with_extension("new");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    for rel in files {
        let dst = tmp.join(rel);
        if let Some(p) = dst.parent() {
            fs::create_dir_all(p)?;
        }
        fs::copy(from.join(rel), dst)?;
    }
    let _ = fs::remove_dir_all(to);
    fs::rename(&tmp, to)
}

/// What the guard keeps between sessions; written into state.txt beside `next_slot`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Ledger {
    /// file -> (op that wrote it, how ViceSave left it)
    pub owned: BTreeMap<String, (i32, Stamp)>,
    pub shared: BTreeSet<String>,
    pub retired: BTreeSet<i32>,
    pub halted: Option<String>,
}

impl Ledger {
    pub fn parse(text: &str) -> Ledger {
        let mut l = Ledger::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "owned" => {
                    let f: Vec<&str> = v.splitn(4, '|').collect();
                    if let [op, size, hash, name] = f[..] {
                        if let (Ok(op), Ok(size), Ok(hash)) =
                            (op.parse(), size.parse(), u64::from_str_radix(hash, 16))
                        {
                            l.owned.insert(name.to_string(), (op, Stamp { size, hash }));
                        }
                    }
                }
                "shared" => {
                    l.shared.insert(v.to_string());
                }
                "retired" => {
                    if let Ok(op) = v.parse() {
                        l.retired.insert(op);
                    }
                }
                "autosave_halted" => l.halted = Some(v.to_string()),
                _ => {}
            }
        }
        l
    }

    pub fn write(&self, out: &mut String) {
        for (name, (op, s)) in &self.owned {
            out.push_str(&format!("owned = {op}|{}|{:016x}|{name}\n", s.size, s.hash));
        }
        for name in &self.shared {
            out.push_str(&format!("shared = {name}\n"));
        }
        for op in &self.retired {
            out.push_str(&format!("retired = {op}\n"));
        }
        if let Some(h) = &self.halted {
            out.push_str(&format!("autosave_halted = {h}\n"));
        }
    }

    fn files_of(&self, op: i32) -> Vec<(&String, Stamp)> {
        self.owned.iter().filter(|(_, (o, _))| *o == op).map(|(n, (_, s))| (n, *s)).collect()
    }
}

pub struct Guard {
    pub save_dir: Option<PathBuf>,
    /// `ViceSave\` (holds `guard\` and kept `guard-<time>\` copies)
    pub home: PathBuf,
    pub ledger: Ledger,
    before: Option<Snapshot>,
}

/// What a finished save did, for the log.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub claimed: Vec<String>,
    pub now_shared: Vec<String>,
    /// files ViceSave didn't own that a key save changed (a copy of the old ones is in guard\)
    pub overwrote: Vec<String>,
    /// set when an autosave changed a file ViceSave didn't own: autosave is halted
    pub breach: Option<String>,
    /// the save rewrote files this op already owned (or shared ones)
    pub touched_own: bool,
}

impl Guard {
    pub fn new(save_dir: Option<PathBuf>, home: PathBuf, ledger: Ledger) -> Guard {
        Guard { save_dir, home, ledger, before: None }
    }

    /// Ok when an autosave may go to `op`. May retire `op` when the player has saved over its files.
    pub fn autosave_ok(&mut self, op: i32) -> Result<(), String> {
        if let Some(h) = &self.ledger.halted {
            return Err(format!("autosave is halted: {h}"));
        }
        let Some(dir) = &self.save_dir else {
            return Err("save_dir isn't set, so ViceSave can't tell your saves from its own".into());
        };
        if self.ledger.retired.contains(&op) {
            return Err(format!("op {op} holds a save you made"));
        }
        let files: Vec<(String, Stamp)> =
            self.ledger.files_of(op).into_iter().map(|(n, s)| (n.clone(), s)).collect();
        if files.is_empty() {
            return Err(format!("op {op} isn't learned yet (press the save key for it once)"));
        }
        let now = snapshot(dir).map_err(|e| format!("can't read save_dir: {e}"))?;
        for (name, stamp) in files {
            if now.get(&name).is_some_and(|s| *s != stamp) {
                self.ledger.retired.insert(op);
                return Err(format!("you saved over op {op} ({name}); it's yours now"));
            }
        }
        Ok(())
    }

    /// Snapshots the folder and copies every file ViceSave doesn't own to `guard\`. An Err means don't save.
    pub fn before_save(&mut self) -> Result<(), String> {
        self.before = None;
        let Some(dir) = &self.save_dir else { return Ok(()) };
        let snap = snapshot(dir).map_err(|e| format!("can't read save_dir: {e}"))?;
        let theirs: Vec<&String> = snap.keys().filter(|n| !self.ledger.owned.contains_key(*n)).collect();
        copy_set(dir, &theirs, &self.home.join("guard")).map_err(|e| format!("can't back up your saves: {e}"))?;
        self.before = Some(snap);
        Ok(())
    }

    /// Compares the folder with the snapshot from `before_save`. `stamp` names a kept guard copy on a breach.
    pub fn after_save(&mut self, op: i32, auto: bool, stamp: &str) -> Outcome {
        let mut out = Outcome::default();
        let (Some(dir), Some(before)) = (&self.save_dir, self.before.take()) else { return out };
        let after = match snapshot(dir) {
            Ok(s) => s,
            Err(e) => {
                if auto {
                    out.breach = Some(format!("can't check save_dir after an autosave: {e}"));
                    self.ledger.halted = out.breach.clone();
                }
                return out;
            }
        };
        let changed: Vec<(&String, &Stamp)> =
            after.iter().filter(|(n, s)| before.get(*n) != Some(*s)).collect();
        for (name, s) in changed {
            if self.ledger.shared.contains(name) {
                out.touched_own = true;
                continue;
            }
            match self.ledger.owned.get(name).map(|(o, _)| *o) {
                Some(o) if o == op => {
                    self.ledger.owned.insert(name.clone(), (op, *s));
                    out.touched_own = true;
                }
                Some(_) => {
                    self.ledger.owned.remove(name);
                    self.ledger.shared.insert(name.clone());
                    out.now_shared.push(name.clone());
                }
                None if before.contains_key(name) && auto => {
                    out.breach.get_or_insert_with(|| format!("an autosave changed {name}, which isn't ViceSave's"));
                }
                None => {
                    if before.contains_key(name) {
                        out.overwrote.push(name.clone());
                    }
                    self.ledger.owned.insert(name.clone(), (op, *s));
                    out.claimed.push(name.clone());
                }
            }
        }
        if let Some(b) = &out.breach {
            let kept = self.home.join(format!("guard-{stamp}"));
            let _ = fs::rename(self.home.join("guard"), &kept);
            self.ledger.halted = Some(format!("{b}; the copy from before it is in {}", kept.display()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(tag: &str) -> Tmp {
            let p = std::env::temp_dir().join(format!("vicesave-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(p.join("saves")).unwrap();
            fs::create_dir_all(p.join("home")).unwrap();
            Tmp(p)
        }
        fn put(&self, name: &str, body: &str) {
            fs::write(self.0.join("saves").join(name), body).unwrap();
        }
        fn guard(&self) -> Guard {
            Guard::new(Some(self.0.join("saves")), self.0.join("home"), Ledger::default())
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A save by `op` that writes `name`.
    fn save(g: &mut Guard, t: &Tmp, op: i32, auto: bool, name: &str, body: &str) -> Outcome {
        g.before_save().unwrap();
        t.put(name, body);
        g.after_save(op, auto, "t")
    }

    #[test]
    fn no_save_dir_no_autosave() {
        let mut g = Guard::new(None, PathBuf::from("."), Ledger::default());
        assert!(g.autosave_ok(0).unwrap_err().contains("save_dir"));
    }

    #[test]
    fn unlearned_op_is_refused() {
        let t = Tmp::new("unlearned");
        let mut g = t.guard();
        assert!(g.autosave_ok(0).unwrap_err().contains("isn't learned"));
    }

    #[test]
    fn key_save_learns_then_autosave_may_reuse() {
        let t = Tmp::new("learn");
        t.put("player1.sav", "mine");
        let mut g = t.guard();
        let o = save(&mut g, &t, 0, false, "slot0.sav", "vs-1");
        assert_eq!(o.claimed, ["slot0.sav"]);
        assert!(o.overwrote.is_empty());
        assert!(g.autosave_ok(0).is_ok());
        let o = save(&mut g, &t, 0, true, "slot0.sav", "vs-2");
        assert_eq!(o.breach, None);
        assert!(g.autosave_ok(0).is_ok());
        // the player's save was backed up before each save, and never claimed
        assert_eq!(fs::read_to_string(t.0.join("home/guard/player1.sav")).unwrap(), "mine");
        assert!(!g.ledger.owned.contains_key("player1.sav"));
    }

    #[test]
    fn player_saving_over_a_slot_retires_it_for_good() {
        let t = Tmp::new("retire");
        let mut g = t.guard();
        save(&mut g, &t, 1, false, "slot1.sav", "vs");
        t.put("slot1.sav", "player saved here in game");
        assert!(g.autosave_ok(1).unwrap_err().contains("yours now"));
        assert!(g.ledger.retired.contains(&1));
        // even if the file went back the way it was
        t.put("slot1.sav", "vs");
        assert!(g.autosave_ok(1).is_err());
    }

    #[test]
    fn autosave_touching_a_player_file_halts_and_keeps_the_copy() {
        let t = Tmp::new("breach");
        t.put("player1.sav", "mine");
        let mut g = t.guard();
        save(&mut g, &t, 0, false, "slot0.sav", "vs");
        let o = save(&mut g, &t, 0, true, "player1.sav", "clobbered");
        assert!(o.breach.unwrap().contains("player1.sav"));
        assert!(g.autosave_ok(0).unwrap_err().contains("halted"));
        assert_eq!(fs::read_to_string(t.0.join("home/guard-t/player1.sav")).unwrap(), "mine");
        assert!(!g.ledger.owned.contains_key("player1.sav"));
    }

    #[test]
    fn a_file_two_ops_write_is_shared() {
        let t = Tmp::new("shared");
        let mut g = t.guard();
        g.before_save().unwrap();
        t.put("slot0.sav", "a");
        t.put("index.dat", "1");
        g.after_save(0, false, "t");
        g.before_save().unwrap();
        t.put("slot1.sav", "b");
        t.put("index.dat", "2");
        let o = g.after_save(1, false, "t");
        assert_eq!(o.now_shared, ["index.dat"]);
        // an autosave that touches the shared index is fine
        g.before_save().unwrap();
        t.put("slot0.sav", "a2");
        t.put("index.dat", "3");
        assert_eq!(g.after_save(0, true, "t").breach, None);
    }

    #[test]
    fn key_save_over_an_existing_file_is_reported() {
        let t = Tmp::new("overwrite");
        t.put("slot0.sav", "player's");
        let mut g = t.guard();
        let o = save(&mut g, &t, 0, false, "slot0.sav", "vs");
        assert_eq!(o.overwrote, ["slot0.sav"]);
        assert_eq!(fs::read_to_string(t.0.join("home/guard/slot0.sav")).unwrap(), "player's");
    }

    #[test]
    fn ledger_round_trips() {
        let mut l = Ledger::default();
        l.owned.insert("a b/slot|0.sav".into(), (2, Stamp { size: 10, hash: 0xabc }));
        l.shared.insert("index.dat".into());
        l.retired.insert(1);
        l.halted = Some("why".into());
        let mut s = String::new();
        l.write(&mut s);
        assert_eq!(Ledger::parse(&s), l);
    }
}
