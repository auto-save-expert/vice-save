//! The real game behind `saver::Game`. Windows only.

use crate::hook::{self, check as c, need, Entity, A};
use crate::saver::Game;
use crate::guard::{Guard, Ledger};
use std::collections::HashSet;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct VhGame {
    have: HashSet<u64>,
    log: Option<File>,
    state: PathBuf,
    next_slot: u32,
    learned: Option<(i32, bool)>,
    guard: Guard,
}

pub struct State {
    /// 0-based
    pub next_slot: u32,
    /// first_op and whether a key save proved it
    pub learned: Option<(i32, bool)>,
    pub ledger: Ledger,
}

/// `state.txt`: `next_slot = N` (1-based), `first_op = N`, `first_op_proven = yes|no` and the guard's ledger.
pub fn read_state(state: &Path) -> State {
    let text = std::fs::read_to_string(state).unwrap_or_default();
    let get = |key: &str| {
        text.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == key).then(|| v.trim().to_string())
        })
    };
    let next_slot = get("next_slot").and_then(|v| v.parse::<u32>().ok()).map_or(0, |n| n.saturating_sub(1));
    let learned = get("first_op").and_then(|v| v.parse().ok()).map(|op| (op, get("first_op_proven").as_deref() == Some("yes")));
    State { next_slot, learned, ledger: Ledger::parse(&text) }
}

/// `%NAME%` replaced by the environment variable, left as it is when unset.
pub fn expand(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let name = &after[..b];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => out.push_str(&rest[a..a + b + 2]),
                }
                rest = &after[b + 1..];
            }
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

impl VhGame {
    pub fn new(log: Option<File>, state: PathBuf, st: State, guard: Guard) -> VhGame {
        let have = c::ALL.iter().map(|(_, id)| *id).filter(|&id| hook::exists(id)).collect();
        VhGame { have, log, state, next_slot: st.next_slot, learned: st.learned, guard }
    }

    fn write_state(&mut self) {
        let mut text = format!(
            "# Written by ViceSave. next_slot: where the next save goes. owned/shared/retired: which save files\n\
             # are ViceSave's, so autosave never goes over yours. Remove autosave_halted to let autosave run again.\n\
             next_slot = {}\n",
            self.next_slot + 1
        );
        if let Some((op, proven)) = self.learned {
            text.push_str(&format!("first_op = {op}\nfirst_op_proven = {}\n", if proven { "yes" } else { "no" }));
        }
        self.guard.ledger.write(&mut text);
        if let Err(e) = std::fs::write(&self.state, text) {
            self.log(&format!("cannot write state.txt: {e}"));
        }
    }

    fn has(&self, id: u64) -> bool {
        self.have.contains(&id)
    }

    fn me(&self) -> Entity {
        hook::call_entity(need::PLAYER_PED_ID, &[])
    }

    fn player(&self) -> i32 {
        hook::call_i32(need::GET_PLAYER_INDEX, &[])
    }
}

impl Game for VhGame {
    fn queue(&mut self, op: i32) -> bool {
        hook::call_bool(need::QUEUE_SAVEGAME_OPERATION, &[A::I(op)])
    }

    fn status(&mut self, op: i32) -> i32 {
        hook::call_i32(need::GET_STATUS_OF_SAVEGAME_OPERATION, &[A::I(op)])
    }

    fn blocked(&mut self) -> Option<&'static str> {
        let (me, pl) = (self.me(), self.player());
        if me == Entity::default() {
            return Some("no player yet");
        }
        let is = |id: u64, args: &[A]| self.has(id) && hook::call_bool(id, args);
        if self.has(c::IS_PLAYER_PLAYING) && !hook::call_bool(c::IS_PLAYER_PLAYING, &[A::I(pl)]) {
            return Some("the player isn't in control");
        }
        if is(c::GET_IS_LOADING_SCREEN_ACTIVE, &[]) {
            return Some("a loading screen is up");
        }
        if is(c::IS_SCREEN_FADED_OUT, &[]) {
            return Some("the screen is faded out");
        }
        if is(c::IS_PLAYER_SWITCH_IN_PROGRESS, &[]) {
            return Some("a character switch is running");
        }
        if is(c::IS_PED_DEAD_OR_DYING, &[A::E(me), A::B(true)]) {
            return Some("you're dead");
        }
        if self.has(c::GET_PLAYER_WANTED_LEVEL)
            && hook::call_i32(c::GET_PLAYER_WANTED_LEVEL, &[A::I(pl)]) > 0
        {
            return Some("you're wanted");
        }
        if is(c::IS_ENTITY_IN_AIR, &[A::E(me)]) {
            return Some("you're in the air");
        }
        if is(c::IS_PED_RAGDOLL, &[A::E(me)]) {
            return Some("you're ragdolling");
        }
        if is(c::IS_PED_SWIMMING, &[A::E(me)]) {
            return Some("you're swimming");
        }
        None
    }

    fn notify(&mut self, msg: &str) {
        hook::notify(msg)
    }

    fn log(&mut self, line: &str) {
        hook::log(line);
        if let Some(f) = &mut self.log {
            let _ = writeln!(f, "{line}");
        }
    }

    fn remember(&mut self, next_slot: u32) {
        self.next_slot = next_slot;
        self.write_state();
    }

    fn autosave_ok(&mut self, op: i32) -> Result<(), String> {
        let retired = self.guard.ledger.retired.len();
        let r = self.guard.autosave_ok(op);
        if self.guard.ledger.retired.len() != retired {
            self.write_state();
        }
        r
    }

    fn before_save(&mut self) -> Result<(), String> {
        self.guard.before_save()
    }

    fn remember_op(&mut self, first_op: i32, proven: bool) {
        self.learned = Some((first_op, proven));
        self.write_state();
    }

    fn after_save(&mut self, op: i32, auto: bool) -> Option<bool> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let watched = self.guard.save_dir.is_some();
        let o = self.guard.after_save(op, auto, &stamp.to_string());
        let wrote = !o.claimed.is_empty() || o.touched_own || !o.now_shared.is_empty() || o.breach.is_some();
        if !o.claimed.is_empty() {
            self.log(&format!("op {op} wrote {}: ViceSave's now", o.claimed.join(", ")));
        }
        if !o.now_shared.is_empty() {
            self.log(&format!("shared by more than one op, never claimed: {}", o.now_shared.join(", ")));
        }
        if !o.overwrote.is_empty() {
            let msg = format!("the key save replaced {}; the old copy is in ViceSave\\guard", o.overwrote.join(", "));
            self.log(&msg);
            self.notify(&format!("ViceSave: {msg}"));
        }
        if let Some(b) = &o.breach {
            self.log(&format!("AUTOSAVE HALTED: {b}"));
            self.notify("ViceSave: autosave touched a save that isn't its own and is now off. See vicesave.log");
        }
        self.write_state();
        watched.then_some(wrote)
    }
}
