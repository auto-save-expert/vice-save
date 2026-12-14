//! What ViceSave does each frame, free of the game so it can be tested anywhere. The game side is the `Game`
//! trait (`game.rs` on Windows, `Fake` in the tests).
//!
//! Saves rotate through `slots` slots: slot k (0-based) queues op `first_op + k`, and the next slot moves on
//! only when the game takes the request. The slot to use next is handed to `Game::remember` so it survives a
//! restart.
//!
//! An autosave never goes to a slot holding a player's save: `Game::autosave_ok` must pass for the slot (see
//! `guard.rs`), and a slot that fails is skipped. With no slot passing, autosave waits.
//!
//! What the save natives' argument and status codes mean is not known yet, so every queue call and every status
//! change is logged. That log is how the right `first_op` gets found.

use crate::config::{key_name, Config};

/// Highest first_op the op key steps to before it wraps back to 0.
pub const OP_MAX: i32 = 31;
/// How long an autosave that is blocked waits before it checks again.
pub const RETRY_SECS: f64 = 5.0;

pub trait Game {
    /// `_QUEUE_SAVEGAME_OPERATION(op)`: true when the game took the request.
    fn queue(&mut self, op: i32) -> bool;
    /// `_GET_STATUS_OF_SAVEGAME_OPERATION(op)`.
    fn status(&mut self, op: i32) -> i32;
    /// Why saving now would be a bad idea, or None when it looks safe.
    fn blocked(&mut self) -> Option<&'static str>;
    fn notify(&mut self, msg: &str);
    fn log(&mut self, line: &str);
    /// Keep the 0-based slot the next save goes to.
    fn remember(&mut self, next_slot: u32);
    /// Ok when an autosave may write `op` without touching a save the player made.
    fn autosave_ok(&mut self, op: i32) -> Result<(), String>;
    /// Called just before queueing; an Err cancels the save.
    fn before_save(&mut self) -> Result<(), String>;
    /// Called when the watch on a save ends: Some(true) when the save folder changed, Some(false) when it
    /// didn't, None when there is no save folder to look at.
    fn after_save(&mut self, op: i32, auto: bool) -> Option<bool>;
    /// Keep `first_op`, and whether a key save has proven it writes a save.
    fn remember_op(&mut self, first_op: i32, proven: bool);
}

#[derive(Default, Clone, Copy)]
pub struct Input {
    pub save: bool,
    pub step_op: bool,
}

struct Watch {
    slot: u32,
    op: i32,
    started: f64,
    took: bool,
    last: Option<i32>,
    auto: bool,
}

pub struct Saver {
    cfg: Config,
    first_op: i32,
    /// A key save with `first_op` changed the save folder. Until then key saves go to slot 1 only, try the
    /// next op when one writes nothing, and there's no autosave.
    proven: bool,
    slot: u32,
    watch: Option<Watch>,
    next_auto: Option<f64>,
    last_block: Option<String>,
}

impl Saver {
    /// `next_slot` is what `Game::remember` last kept; out of range (fewer slots now) starts at slot 1.
    /// `learned` is what `Game::remember_op` last kept; it wins over `cfg.first_op`.
    pub fn new(cfg: Config, now: f64, next_slot: u32, learned: Option<(i32, bool)>) -> Saver {
        let next_auto = (cfg.interval_min > 0).then_some(now + cfg.interval_min as f64 * 60.0);
        let (first_op, proven) = learned.unwrap_or((cfg.first_op, false));
        let slot = if proven && next_slot < cfg.slots { next_slot } else { 0 };
        Saver { first_op, proven, slot, cfg, watch: None, next_auto, last_block: None }
    }

    pub fn proven(&self) -> bool {
        self.proven
    }

    /// The op the next save queues.
    pub fn op(&self) -> i32 {
        self.first_op + self.slot as i32
    }

    /// 0-based slot the next save goes to.
    pub fn slot(&self) -> u32 {
        self.slot
    }

    pub fn busy(&self) -> bool {
        self.watch.is_some()
    }

    pub fn tick(&mut self, g: &mut dyn Game, now: f64, input: Input) {
        if let Some(w) = &mut self.watch {
            let s = g.status(w.op);
            if w.last != Some(s) {
                g.log(&format!("{:>8.3}s  status({}) = {s}", now - w.started, w.op));
                w.last = Some(s);
            }
            if now - w.started >= self.cfg.watch_secs as f64 {
                let w = self.watch.take().unwrap();
                let wrote = g.after_save(w.op, w.auto);
                let last = w.last.map_or("none".into(), |s| s.to_string());
                g.log(&format!(
                    "end of watch: slot {} op {} queued={} last status {last}",
                    w.slot + 1,
                    w.op,
                    w.took
                ));
                if self.proven && wrote.is_some() {
                    // Proven ops are the ones that write files, and the game answers `queued=false` for them
                    // (issue #1 log), so the slot moves on when the save folder changed, not only on `took`.
                    if wrote == Some(true) && !w.took {
                        self.slot = (w.slot + 1) % self.cfg.slots;
                        g.remember(self.slot);
                    } else if wrote == Some(false) {
                        g.log(&format!(
                            "slot {} op {}: the save folder didn't change (queued={}, last status {last})",
                            w.slot + 1,
                            w.op,
                            w.took
                        ));
                    }
                }
                if !w.auto && !self.proven && wrote.is_some() {
                    self.learn(g, w.op, wrote == Some(true));
                } else if !w.auto {
                    g.notify(&format!(
                        "ViceSave: slot {} (op {}) {}, last status {last}. See vicesave.log",
                        w.slot + 1,
                        w.op,
                        if w.took { "queued" } else { "refused" }
                    ));
                }
            }
        }

        if input.step_op {
            if self.busy() {
                g.notify("ViceSave: still watching the last save");
            } else {
                self.first_op = if self.first_op >= OP_MAX { 0 } else { self.first_op + 1 };
                self.proven = false;
                self.slot = 0;
                g.remember_op(self.first_op, false);
                let last = self.first_op + self.cfg.slots as i32 - 1;
                g.notify(&format!(
                    "ViceSave: slots use ops {}-{last}, next is slot {} (op {}). {} to try it",
                    self.first_op,
                    self.slot + 1,
                    self.op(),
                    key_name(self.cfg.save_key)
                ));
            }
        }

        if input.save {
            if self.busy() {
                g.notify("ViceSave: still watching the last save");
            } else if let Some(why) = g.blocked() {
                g.notify(&format!("ViceSave: not now, {why}"));
                g.log(&format!("manual save refused: {why}"));
            } else {
                self.start(g, now, self.slot, false);
            }
        }

        if let Some(at) = self.next_auto {
            if now >= at && !self.busy() && !self.proven {
                self.next_auto = Some(now + RETRY_SECS);
            } else if now >= at && !self.busy() {
                match g.blocked().map(String::from).map_or_else(|| self.pick_auto_slot(g), Err) {
                    Err(why) => {
                        if self.last_block.as_deref() != Some(why.as_str()) {
                            g.log(&format!("autosave waiting: {why}"));
                            self.last_block = Some(why);
                        }
                        self.next_auto = Some(now + RETRY_SECS);
                    }
                    Ok(slot) => self.start(g, now, slot, true),
                }
            }
        }
    }

    /// The end of a key save while the op isn't proven yet: keep it if the save folder changed, otherwise move
    /// on to the next op for the next press.
    fn learn(&mut self, g: &mut dyn Game, op: i32, wrote: bool) {
        if wrote {
            self.proven = true;
            self.slot = 1 % self.cfg.slots;
            g.remember_op(self.first_op, true);
            g.remember(self.slot);
            g.log(&format!("op {op} saves: kept as first_op"));
            let more = self.cfg.slots - 1;
            g.notify(&if more == 0 {
                "ViceSave: saved. Autosave is ready".to_string()
            } else {
                format!(
                    "ViceSave: saved to slot 1. Press {} {more} more time{} to set up the other slots",
                    key_name(self.cfg.save_key),
                    if more == 1 { "" } else { "s" }
                )
            });
        } else if self.first_op >= OP_MAX {
            g.log(&format!("no op from 0 to {OP_MAX} wrote a save"));
            g.notify("ViceSave: couldn't find a way to save on this game build. Please send vicesave.log");
        } else {
            self.first_op += 1;
            g.remember_op(self.first_op, false);
            g.log(&format!("op {op} wrote nothing; trying op {} next", self.first_op));
            g.notify(&format!(
                "ViceSave: that didn't save. Press {} again to try the next way ({} of {})",
                key_name(self.cfg.save_key),
                self.first_op + 1,
                OP_MAX + 1
            ));
        }
    }

    /// The first slot from the next one on that an autosave may use; the reasons when none may.
    fn pick_auto_slot(&mut self, g: &mut dyn Game) -> Result<u32, String> {
        let mut why = Vec::new();
        for k in 0..self.cfg.slots {
            let slot = (self.slot + k) % self.cfg.slots;
            match g.autosave_ok(self.first_op + slot as i32) {
                Ok(()) => return Ok(slot),
                Err(e) => why.push(format!("slot {}: {e}", slot + 1)),
            }
        }
        Err(format!("no slot is safe to autosave to ({})", why.join("; ")))
    }

    fn start(&mut self, g: &mut dyn Game, now: f64, slot: u32, auto: bool) {
        let op = self.first_op + slot as i32;
        if let Err(e) = g.before_save() {
            g.log(&format!("save to slot {} cancelled: {e}", slot + 1));
            g.notify(&format!("ViceSave: save cancelled, {e}"));
            if auto {
                self.next_auto = Some(now + RETRY_SECS);
            }
            return;
        }
        let took = g.queue(op);
        g.log(&format!(
            "{} save to slot {}/{}: _QUEUE_SAVEGAME_OPERATION({op}) -> {took}",
            if auto { "auto" } else { "key" },
            slot + 1,
            self.cfg.slots
        ));
        if took && self.proven {
            self.slot = (slot + 1) % self.cfg.slots;
            g.remember(self.slot);
            if auto {
                g.notify(&format!("ViceSave: autosaving to slot {}", slot + 1));
            }
        }
        self.watch = Some(Watch { slot, op, started: now, took, last: None, auto });
        self.last_block = None;
        if self.cfg.interval_min > 0 {
            self.next_auto = Some(now + self.cfg.interval_min as f64 * 60.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        queued: Vec<i32>,
        status: i32,
        block: Option<&'static str>,
        refuse: bool,
        /// ops autosave may not use
        theirs: Vec<i32>,
        after: Vec<(i32, bool)>,
        /// what after_save reports: None = no save folder
        wrote: Option<bool>,
        ops: Vec<(i32, bool)>,
        notes: Vec<String>,
        log: Vec<String>,
        kept: Vec<u32>,
    }

    impl Game for Fake {
        fn queue(&mut self, op: i32) -> bool {
            self.queued.push(op);
            !self.refuse
        }
        fn status(&mut self, _: i32) -> i32 {
            self.status
        }
        fn blocked(&mut self) -> Option<&'static str> {
            self.block
        }
        fn notify(&mut self, m: &str) {
            self.notes.push(m.into())
        }
        fn log(&mut self, l: &str) {
            self.log.push(l.into())
        }
        fn remember(&mut self, s: u32) {
            self.kept.push(s)
        }
        fn autosave_ok(&mut self, op: i32) -> Result<(), String> {
            if self.theirs.contains(&op) {
                Err(format!("op {op} holds a save you made"))
            } else {
                Ok(())
            }
        }
        fn before_save(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn after_save(&mut self, op: i32, auto: bool) -> Option<bool> {
            self.after.push((op, auto));
            self.wrote
        }
        fn remember_op(&mut self, op: i32, proven: bool) {
            self.ops.push((op, proven))
        }
    }

    const PROVEN: Option<(i32, bool)> = Some((0, true));

    const SAVE: Input = Input { save: true, step_op: false };
    const STEP: Input = Input { save: false, step_op: true };
    const NONE: Input = Input { save: false, step_op: false };

    #[test]
    fn key_save_logs_each_status_change_then_reports() {
        let mut g = Fake::default();
        let mut s = Saver::new(Config::default(), 0.0, 0, PROVEN);
        s.tick(&mut g, 1.0, SAVE);
        assert_eq!(g.queued, [0]);
        s.tick(&mut g, 1.1, NONE);
        g.status = 2;
        s.tick(&mut g, 1.2, NONE);
        s.tick(&mut g, 1.3, NONE);
        let changes = g.log.iter().filter(|l| l.contains("status(0)")).count();
        assert_eq!(changes, 2);
        s.tick(&mut g, 21.5, NONE);
        assert!(!s.busy());
        assert!(g.notes.last().unwrap().contains("slot 1 (op 0) queued, last status 2"));
    }

    #[test]
    fn no_second_save_while_watching() {
        let mut g = Fake::default();
        let mut s = Saver::new(Config::default(), 0.0, 0, PROVEN);
        s.tick(&mut g, 1.0, SAVE);
        s.tick(&mut g, 2.0, SAVE);
        s.tick(&mut g, 3.0, STEP);
        assert_eq!(g.queued.len(), 1);
        assert_eq!(s.op(), 1); // slot 2 next, first_op not stepped
    }

    #[test]
    fn op_key_steps_and_wraps() {
        let mut g = Fake::default();
        let mut s = Saver::new(Config::default(), 0.0, 0, Some((OP_MAX - 1, true)));
        s.tick(&mut g, 0.0, STEP);
        assert_eq!(s.op(), OP_MAX);
        s.tick(&mut g, 0.1, STEP);
        assert_eq!(s.op(), 0);
        s.tick(&mut g, 0.2, SAVE);
        assert_eq!(g.queued, [0]);
    }

    #[test]
    fn blocked_key_save_does_nothing() {
        let mut g = Fake { block: Some("you're wanted"), ..Fake::default() };
        let mut s = Saver::new(Config::default(), 0.0, 0, PROVEN);
        s.tick(&mut g, 1.0, SAVE);
        assert!(g.queued.is_empty());
        assert!(g.notes[0].contains("you're wanted"));
    }

    #[test]
    fn autosave_waits_for_a_safe_moment_and_logs_once() {
        let mut g = Fake { block: Some("you're wanted"), ..Fake::default() };
        let mut s = Saver::new(Config { interval_min: 1, ..Config::default() }, 0.0, 0, PROVEN);
        s.tick(&mut g, 59.0, NONE);
        assert!(g.queued.is_empty());
        s.tick(&mut g, 60.0, NONE);
        s.tick(&mut g, 65.0, NONE);
        assert!(g.queued.is_empty());
        assert_eq!(g.log.iter().filter(|l| l.contains("waiting")).count(), 1);
        g.block = None;
        s.tick(&mut g, 70.0, NONE);
        assert_eq!(g.queued, [0]);
        // the next one is a full interval later, in the next slot
        s.tick(&mut g, 100.0, NONE);
        s.tick(&mut g, 129.0, NONE);
        assert_eq!(g.queued.len(), 1);
        s.tick(&mut g, 130.0, NONE);
        assert_eq!(g.queued, [0, 1]);
    }

    #[test]
    fn interval_off_never_autosaves() {
        let mut g = Fake::default();
        let mut s = Saver::new(Config { interval_min: 0, ..Config::default() }, 0.0, 0, PROVEN);
        for t in 0..10_000 {
            s.tick(&mut g, t as f64, NONE);
        }
        assert!(g.queued.is_empty());
    }

    /// Runs one key save and lets its watch finish.
    fn save_once(s: &mut Saver, g: &mut Fake, t: &mut f64) {
        s.tick(g, *t, SAVE);
        *t += 30.0;
        s.tick(g, *t, NONE);
    }

    #[test]
    fn three_slots_rotate_and_wrap() {
        let mut g = Fake::default();
        let mut s = Saver::new(Config::default(), 0.0, 0, PROVEN);
        let mut t = 1.0;
        for _ in 0..7 {
            save_once(&mut s, &mut g, &mut t);
        }
        assert_eq!(g.queued, [0, 1, 2, 0, 1, 2, 0]);
        assert_eq!(g.kept, [1, 2, 0, 1, 2, 0, 1]);
    }

    #[test]
    fn rotation_starts_after_first_op() {
        let mut g = Fake::default();
        let mut s = Saver::new(Config { slots: 2, ..Config::default() }, 0.0, 0, Some((4, true)));
        let mut t = 1.0;
        for _ in 0..3 {
            save_once(&mut s, &mut g, &mut t);
        }
        assert_eq!(g.queued, [4, 5, 4]);
    }

    #[test]
    fn a_refused_save_keeps_its_slot() {
        let mut g = Fake { refuse: true, ..Fake::default() };
        let mut s = Saver::new(Config::default(), 0.0, 1, PROVEN);
        let mut t = 1.0;
        save_once(&mut s, &mut g, &mut t);
        save_once(&mut s, &mut g, &mut t);
        assert_eq!(g.queued, [1, 1]);
        assert!(g.kept.is_empty());
        assert!(g.notes.last().unwrap().contains("slot 2 (op 1) refused"));
    }

    #[test]
    fn a_save_the_game_answers_false_to_still_moves_the_slot_when_it_wrote() {
        // issue #1: ops that write a save returned queued=false, so the slot never moved on
        let mut g = Fake { refuse: true, wrote: Some(true), ..Fake::default() };
        let mut s = Saver::new(Config::default(), 0.0, 1, PROVEN);
        let mut t = 1.0;
        save_once(&mut s, &mut g, &mut t);
        save_once(&mut s, &mut g, &mut t);
        assert_eq!(g.queued, [1, 2]);
        assert_eq!(g.kept, [2, 0]);
    }

    #[test]
    fn a_proven_save_that_wrote_nothing_is_logged_and_keeps_its_slot() {
        let mut g = Fake { refuse: true, wrote: Some(false), ..Fake::default() };
        let mut s = Saver::new(Config::default(), 0.0, 1, PROVEN);
        let mut t = 1.0;
        save_once(&mut s, &mut g, &mut t);
        assert_eq!(s.slot(), 1);
        assert!(g.log.last().unwrap().contains("save folder didn't change"));
    }

    #[test]
    fn remembered_slot_past_a_smaller_rotation_starts_over() {
        let s = Saver::new(Config { slots: 2, ..Config::default() }, 0.0, 5, PROVEN);
        assert_eq!(s.slot(), 0);
        let s = Saver::new(Config::default(), 0.0, 2, PROVEN);
        assert_eq!(s.slot(), 2);
    }

    #[test]
    fn autosave_skips_slots_holding_player_saves() {
        let mut g = Fake { theirs: vec![1], ..Fake::default() };
        let mut s = Saver::new(Config { interval_min: 1, ..Config::default() }, 0.0, 1, PROVEN);
        s.tick(&mut g, 60.0, NONE);
        assert_eq!(g.queued, [2]); // slot 2 (op 1) is the player's, so slot 3
        s.tick(&mut g, 90.0, NONE);
        assert_eq!(g.after, [(2, true)]);
        s.tick(&mut g, 150.0, NONE);
        assert_eq!(g.queued, [2, 0]); // wrapped to slot 1, still not op 1
    }

    #[test]
    fn an_autosave_that_skips_a_player_slot_still_rotates_when_the_game_answers_false() {
        // slot 2 (op 1) is the player's, so the autosave goes to slot 3 (op 2); the next one must be slot 1
        let mut g = Fake { refuse: true, wrote: Some(true), theirs: vec![1], ..Fake::default() };
        let mut s = Saver::new(Config { interval_min: 1, ..Config::default() }, 0.0, 1, PROVEN);
        s.tick(&mut g, 60.0, NONE);
        s.tick(&mut g, 100.0, NONE);
        assert_eq!(g.queued, [2]);
        assert_eq!(s.slot(), 0);
        assert_eq!(g.kept, [0]);
    }

    #[test]
    fn autosave_waits_when_no_slot_is_safe() {
        let mut g = Fake { theirs: vec![0, 1, 2], ..Fake::default() };
        let mut s = Saver::new(Config { interval_min: 1, ..Config::default() }, 0.0, 0, PROVEN);
        for t in 60..200 {
            s.tick(&mut g, t as f64, NONE);
        }
        assert!(g.queued.is_empty());
        assert_eq!(g.log.iter().filter(|l| l.contains("no slot is safe")).count(), 1);
    }

    #[test]
    fn unproven_key_saves_find_the_op_by_themselves() {
        let mut g = Fake { wrote: Some(false), ..Fake::default() };
        let mut s = Saver::new(Config::default(), 0.0, 0, None);
        let mut t = 1.0;
        save_once(&mut s, &mut g, &mut t);
        save_once(&mut s, &mut g, &mut t);
        assert_eq!(g.queued, [0, 1]); // slot 1 each time, the next op each time
        assert!(g.notes.last().unwrap().contains("didn't save"));
        g.wrote = Some(true);
        save_once(&mut s, &mut g, &mut t);
        assert_eq!(g.queued, [0, 1, 2]);
        assert!(s.proven());
        assert_eq!(g.ops.last(), Some(&(2, true)));
        assert!(g.notes.last().unwrap().contains("2 more times"));
        // now it rotates: slot 2 is op 3, slot 3 op 4, then slot 1 again
        save_once(&mut s, &mut g, &mut t);
        save_once(&mut s, &mut g, &mut t);
        save_once(&mut s, &mut g, &mut t);
        assert_eq!(g.queued, [0, 1, 2, 3, 4, 2]);
    }

    #[test]
    fn no_autosave_until_an_op_is_proven() {
        let mut g = Fake { wrote: Some(false), ..Fake::default() };
        let mut s = Saver::new(Config { interval_min: 1, ..Config::default() }, 0.0, 0, None);
        for t in 0..600 {
            s.tick(&mut g, t as f64, NONE);
        }
        assert!(g.queued.is_empty());
    }

    #[test]
    fn without_a_save_folder_the_op_stays_put() {
        let mut g = Fake::default(); // wrote: None
        let mut s = Saver::new(Config::default(), 0.0, 0, None);
        let mut t = 1.0;
        save_once(&mut s, &mut g, &mut t);
        save_once(&mut s, &mut g, &mut t);
        assert_eq!(g.queued, [0, 0]);
        assert!(g.ops.is_empty());
    }

    #[test]
    fn learned_op_survives_a_restart() {
        let s = Saver::new(Config::default(), 0.0, 2, Some((7, true)));
        assert_eq!(s.op(), 9);
        let s = Saver::new(Config::default(), 0.0, 2, Some((7, false)));
        assert_eq!(s.op(), 7); // not proven: slot 1
    }
}
