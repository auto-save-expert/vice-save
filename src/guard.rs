//! Protects player manual saves and archives rotating backup slots.
//!
//! ViceSave triggers the game's built-in autosave (`DO_AUTO_SAVE`, container `SARC0015`), which never
//! touches player manual save slots (`SARC0000`..`SARC0014`). As a second layer of safety:
//!
//! - Before every save, all non-autosave files in `save_dir` are backed up to `mods\ViceSave\guard\`.
//! - After every save, ViceSave diffs `save_dir` against the pre-save snapshot.
//! - Newly written save files are archived into rotating backup folders `mods\ViceSave\slots\slot-1\`,
//!   `slot-2\`, ..., `slot-N\`, so the player can always roll back to any of the last `N` saves.
//! - If an autosave ever modifies an existing non-autosave player file, autosave halts immediately
//!   (until `autosave_halted` is removed from `state.txt`) and preserves the pre-save backup as
//!   `guard-<time>\`.
//! - With no save folder found, autosave stays off (manual hotkey saves still work).

use std::collections::BTreeMap;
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

/// True when `rel` belongs to the game's autosave container (`SARC0015`) or profile metadata
/// (`Player~...`) rather than a player-created manual save slot (`SARC0000`..`SARC0014`).
pub fn is_autosave_path(rel: &str) -> bool {
    rel.split('/').any(|seg| {
        let up = seg.to_ascii_uppercase();
        up.starts_with("SARC0015") || up.starts_with("PLAYER~") || up == "AUTOSAVE"
    })
}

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

/// What the guard keeps between sessions; written into `state.txt` beside `next_slot`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Ledger {
    pub halted: Option<String>,
}

impl Ledger {
    pub fn parse(text: &str) -> Ledger {
        let mut l = Ledger::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            if k.trim() == "autosave_halted" {
                l.halted = Some(v.trim().to_string());
            }
        }
        l
    }

    pub fn write(&self, out: &mut String) {
        if let Some(h) = &self.halted {
            out.push_str(&format!("autosave_halted = {h}\n"));
        }
    }
}

pub struct Guard {
    pub save_dir: Option<PathBuf>,
    /// `ViceSave\` (holds `guard\`, kept `guard-<time>\` copies, and `slots\slot-N\`)
    pub home: PathBuf,
    pub ledger: Ledger,
    before: Option<Snapshot>,
}

/// What a finished save did, for the log.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub written: Vec<String>,
    /// 1-based slot number archived to `slots\slot-N\`, if any
    pub archived_slot: Option<u32>,
    pub archive_err: Option<String>,
    /// set when an autosave changed an existing non-autosave player file: autosave is halted
    pub breach: Option<String>,
}

impl Guard {
    pub fn new(save_dir: Option<PathBuf>, home: PathBuf, ledger: Ledger) -> Guard {
        Guard { save_dir, home, ledger, before: None }
    }

    /// Ok when an autosave is allowed to run.
    pub fn autosave_ok(&self) -> Result<(), String> {
        if let Some(h) = &self.ledger.halted {
            return Err(format!("autosave is halted: {h}"));
        }
        let Some(dir) = &self.save_dir else {
            return Err("save_dir isn't set, so ViceSave can't watch your saves".into());
        };
        if !dir.is_dir() {
            return Err(format!("save_dir {} isn't a folder", dir.display()));
        }
        Ok(())
    }

    /// Snapshots `save_dir` and backs up all non-autosave player files to `guard\`. An Err cancels the save.
    pub fn before_save(&mut self) -> Result<(), String> {
        self.before = None;
        let Some(dir) = &self.save_dir else { return Ok(()) };
        let snap = snapshot(dir).map_err(|e| format!("can't read save_dir: {e}"))?;
        let theirs: Vec<&String> = snap.keys().filter(|n| !is_autosave_path(n)).collect();
        copy_set(dir, &theirs, &self.home.join("guard")).map_err(|e| format!("can't back up your saves: {e}"))?;
        self.before = Some(snap);
        Ok(())
    }

    /// Compares `save_dir` with the snapshot from `before_save`, checks for any player-save breach,
    /// and archives newly written save files into `slots\slot-<slot+1>\`.
    pub fn after_save(&mut self, slot: u32, auto: bool, stamp: &str) -> Outcome {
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
        let changed: Vec<&String> =
            after.iter().filter(|(n, s)| before.get(*n) != Some(*s)).map(|(n, _)| n).collect();
        for name in &changed {
            if auto && before.contains_key(*name) && !is_autosave_path(name) {
                out.breach.get_or_insert_with(|| {
                    format!("an autosave changed {name}, which is not an autosave file")
                });
            }
        }
        if let Some(b) = &out.breach {
            let kept = self.home.join(format!("guard-{stamp}"));
            let _ = fs::rename(self.home.join("guard"), &kept);
            self.ledger.halted = Some(format!("{b}; the copy from before it is in {}", kept.display()));
            return out;
        }
        if !changed.is_empty() {
            let slot_dir = self.home.join("slots").join(format!("slot-{}", slot + 1));
            match copy_set(dir, &changed, &slot_dir) {
                Ok(()) => out.archived_slot = Some(slot + 1),
                Err(e) => out.archive_err = Some(e.to_string()),
            }
            out.written = changed.into_iter().cloned().collect();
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
            let p = self.0.join("saves").join(name);
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(p, body).unwrap();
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

    #[test]
    fn no_save_dir_no_autosave() {
        let g = Guard::new(None, PathBuf::from("."), Ledger::default());
        assert!(g.autosave_ok().unwrap_err().contains("save_dir"));
    }

    #[test]
    fn autosave_archives_sarc0015_into_rotating_slots_and_guards_manual_saves() {
        let t = Tmp::new("archive");
        t.put("SARC0000~aaa/v1/0", "manual-save");
        let mut g = t.guard();
        assert!(g.autosave_ok().is_ok());

        g.before_save().unwrap();
        t.put("SARC0015~bbb/v2/0", "auto-1");
        let o = g.after_save(0, false, "t1");
        assert_eq!(o.breach, None);
        assert_eq!(o.archived_slot, Some(1));
        assert_eq!(o.written, ["SARC0015~bbb/v2/0"]);
        assert_eq!(
            fs::read_to_string(t.0.join("home/slots/slot-1/SARC0015~bbb/v2/0")).unwrap(),
            "auto-1"
        );
        // player's manual save was backed up to guard\
        assert_eq!(
            fs::read_to_string(t.0.join("home/guard/SARC0000~aaa/v1/0")).unwrap(),
            "manual-save"
        );

        g.before_save().unwrap();
        t.put("SARC0015~bbb/v3/0", "auto-2");
        let o = g.after_save(1, true, "t2");
        assert_eq!(o.breach, None);
        assert_eq!(o.archived_slot, Some(2));
        assert_eq!(
            fs::read_to_string(t.0.join("home/slots/slot-2/SARC0015~bbb/v3/0")).unwrap(),
            "auto-2"
        );
    }

    #[test]
    fn autosave_touching_a_manual_save_halts_and_keeps_the_copy() {
        let t = Tmp::new("breach");
        t.put("SARC0000~aaa/v1/0", "mine");
        let mut g = t.guard();
        g.before_save().unwrap();
        t.put("SARC0000~aaa/v1/0", "clobbered");
        let o = g.after_save(0, true, "t");
        assert!(o.breach.unwrap().contains("SARC0000~aaa/v1/0"));
        assert!(g.autosave_ok().unwrap_err().contains("halted"));
        assert_eq!(
            fs::read_to_string(t.0.join("home/guard-t/SARC0000~aaa/v1/0")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn ledger_round_trips() {
        let l = Ledger { halted: Some("why".into()) };
        let mut s = String::new();
        l.write(&mut s);
        assert_eq!(Ledger::parse(&s), l);
    }
}
