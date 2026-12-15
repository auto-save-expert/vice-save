//! What ViceSave does each frame, free of the game so it can be tested anywhere. The game side is the `Game`
//! trait (`game.rs` on Windows, `Fake` in the tests).
//!
//! Saves call the game's `DO_AUTO_SAVE` native (`0xC558FB942845F764`), which writes the autosave container
//! (`SARC0015`) without touching any manual save slots. Each completed save is archived into a rotating
//! backup slot (`mods\ViceSave\slots\slot-1\` .. `slot-N\`) and `next_slot` is persisted in `state.txt`.

use crate::config::Config;

/// How long an autosave that is blocked or refused waits before trying again.
pub const RETRY_SECS: f64 = 5.0;

pub trait Game {
    /// `DO_AUTO_SAVE()`: true when the game queued the autosave.
    fn queue(&mut self) -> bool;
    /// Why saving now would be a bad idea, or None when it looks safe.
    fn blocked(&mut self) -> Option<&'static str>;
    fn notify(&mut self, msg: &str);
    fn log(&mut self, line: &str);
    /// Keep the 0-based backup slot the next save archives to.
    fn remember(&mut self, next_slot: u32);
    /// Ok when an autosave may run safely.
    fn autosave_ok(&mut self) -> Result<(), String>;
    /// Called just before queueing; an Err cancels the save.
    fn before_save(&mut self) -> Result<(), String>;
    /// Called when the watch on a save ends: Some(true) when the save folder changed, Some(false) when it
    /// didn't, None when there is no save folder to look at.
    fn after_save(&mut self, slot: u32, auto: bool) -> Option<bool>;
}

#[derive(Default, Clone, Copy)]
pub struct Input {
    pub save: bool,
}

struct Watch {
    slot: u32,
    started: f64,
    auto: bool,
}

pub struct Saver {
    cfg: Config,
    slot: u32,
    watch: Option<Watch>,
    next_auto: Option<f64>,
    last_block: Option<String>,
}

impl Saver {
    /// `next_slot` is what `Game::remember` last kept; out of range (fewer slots now) starts at slot 1.
    pub fn new(cfg: Config, now: f64, next_slot: u32) -> Saver {
        let next_auto = (cfg.interval_min > 0).then_some(now + cfg.interval_min as f64 * 60.0);
        let slot = if next_slot < cfg.slots { next_slot } else { 0 };
        Saver { slot, cfg, watch: None, next_auto, last_block: None }
    }

    /// 0-based backup slot the next save archives to.
    pub fn slot(&self) -> u32 {
        self.slot
    }

    pub fn busy(&self) -> bool {
        self.watch.is_some()
    }

    pub fn tick(&mut self, g: &mut dyn Game, now: f64, input: Input) {
        if let Some(w) = &self.watch {
            if now - w.started >= self.cfg.watch_secs as f64 {
                let w = self.watch.take().unwrap();
                let wrote = g.after_save(w.slot, w.auto);
                match wrote {
                    Some(true) => {
                        self.slot = (w.slot + 1) % self.cfg.slots;
                        g.remember(self.slot);
                        g.notify(&format!(
                            "ViceSave: {} (slot {}/{})",
                            if w.auto { "autosaved" } else { "saved" },
                            w.slot + 1,
                            self.cfg.slots
                        ));
                    }
                    None => {
                        self.slot = (w.slot + 1) % self.cfg.slots;
                        g.remember(self.slot);
                        if !w.auto {
                            g.notify("ViceSave: saved");
                        }
                    }
                    Some(false) => {
                        g.log(&format!(
                            "slot {}: save was queued but the save folder didn't change",
                            w.slot + 1
                        ));
                        if !w.auto {
                            g.notify("ViceSave: save queued, but no save file changed. See vicesave.log");
                        }
                    }
                }
            }
        }

        if input.save {
            if self.busy() {
                g.notify("ViceSave: still finishing the last save");
            } else if let Some(why) = g.blocked() {
                g.notify(&format!("ViceSave: not now, {why}"));
                g.log(&format!("manual save refused: {why}"));
            } else {
                self.start(g, now, false);
            }
        }

        if let Some(at) = self.next_auto {
            if now >= at && !self.busy() {
                let ready = match g.blocked() {
                    Some(why) => Err(why.to_string()),
                    None => g.autosave_ok(),
                };
                match ready {
                    Err(why) => {
                        if self.last_block.as_deref() != Some(why.as_str()) {
                            g.log(&format!("autosave waiting: {why}"));
                            self.last_block = Some(why);
                        }
                        self.next_auto = Some(now + RETRY_SECS);
                    }
                    Ok(()) => self.start(g, now, true),
                }
            }
        }
    }

    fn start(&mut self, g: &mut dyn Game, now: f64, auto: bool) {
        let slot = self.slot;
        if let Err(e) = g.before_save() {
            g.log(&format!("save to slot {} cancelled: {e}", slot + 1));
            g.notify(&format!("ViceSave: save cancelled, {e}"));
            if auto {
                self.next_auto = Some(now + RETRY_SECS);
            }
            return;
        }
        let took = g.queue();
        g.log(&format!(
            "{} save (slot {}/{}): DO_AUTO_SAVE() -> {took}",
            if auto { "auto" } else { "key" },
            slot + 1,
            self.cfg.slots
        ));
        self.last_block = None;
        if !took {
            if !auto {
                g.notify("ViceSave: game couldn't save right now");
            } else {
                self.next_auto = Some(now + RETRY_SECS);
            }
            return;
        }
        self.watch = Some(Watch { slot, started: now, auto });
        if self.cfg.interval_min > 0 {
            self.next_auto = Some(now + self.cfg.interval_min as f64 * 60.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        queued: u32,
        block: Option<&'static str>,
        refuse: bool,
        auto_err: Option<String>,
        after: Vec<(u32, bool)>,
        wrote: Option<bool>,
        notes: Vec<String>,
        log: Vec<String>,
        kept: Vec<u32>,
    }

    impl Default for Fake {
        fn default() -> Self {
            Fake {
                queued: 0,
                block: None,
                refuse: false,
                auto_err: None,
                after: Vec::new(),
                wrote: Some(true),
                notes: Vec::new(),
                log: Vec::new(),
                kept: Vec::new(),
            }
        }
    }

    impl Game for Fake {
        fn queue(&mut self) -> bool {
            self.queued += 1;
            !self.refuse
        }
        fn blocked(&mut self) -> Option<&'static str> {
            self.block
        }
        fn notify(&mut self, m: &str) {
            self.notes.push(m.into());
        }
        fn log(&mut self, l: &str) {
            self.log.push(l.into());
        }
        fn remember(&mut self, next_slot: u32) {
            self.kept.push(next_slot);
        }
        fn autosave_ok(&mut self) -> Result<(), String> {
            match &self.auto_err {
                Some(e) => Err(e.clone()),
                None => Ok(()),
            }
        }
        fn before_save(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn after_save(&mut self, slot: u32, auto: bool) -> Option<bool> {
            self.after.push((slot, auto));
            self.wrote
        }
    }

    fn cfg() -> Config {
        Config { slots: 3, interval_min: 10, watch_secs: 5, ..Config::default() }
    }

    #[test]
    fn three_slots_rotate_and_wrap() {
        let mut g = Fake::default();
        let mut s = Saver::new(cfg(), 0.0, 0);
        for (i, t) in [1.0, 10.0, 20.0, 30.0].into_iter().enumerate() {
            s.tick(&mut g, t, Input { save: true });
            s.tick(&mut g, t + 5.0, Input::default());
            assert_eq!(g.after[i], ((i % 3) as u32, false));
        }
        assert_eq!(g.kept, [1, 2, 0, 1]);
    }

    #[test]
    fn refused_save_keeps_slot_and_retries_autosave() {
        let mut g = Fake { refuse: true, ..Fake::default() };
        let mut s = Saver::new(cfg(), 0.0, 0);
        s.tick(&mut g, 1.0, Input { save: true });
        assert!(!s.busy());
        assert_eq!(s.slot(), 0);
        assert!(g.kept.is_empty());

        // autosave retries after RETRY_SECS when refused
        g.refuse = true;
        s.tick(&mut g, 600.0, Input::default());
        assert_eq!(g.queued, 2);
        g.refuse = false;
        s.tick(&mut g, 605.0, Input::default());
        assert_eq!(g.queued, 3);
        assert!(s.busy());
    }

    #[test]
    fn autosave_fires_on_timer_and_rotates() {
        let mut g = Fake::default();
        let mut s = Saver::new(cfg(), 0.0, 0);
        s.tick(&mut g, 599.0, Input::default());
        assert_eq!(g.queued, 0);
        s.tick(&mut g, 600.0, Input::default());
        assert_eq!(g.queued, 1);
        s.tick(&mut g, 605.0, Input::default());
        assert_eq!(g.after, [(0, true)]);
        assert_eq!(g.kept, [1]);
        assert!(g.notes.iter().any(|n| n.contains("autosaved (slot 1/3)")));
    }

    #[test]
    fn autosave_waits_for_safe_moment_and_logs_once() {
        let mut g = Fake { block: Some("you're dead"), ..Fake::default() };
        let mut s = Saver::new(cfg(), 0.0, 0);
        s.tick(&mut g, 600.0, Input::default());
        s.tick(&mut g, 605.0, Input::default());
        s.tick(&mut g, 610.0, Input::default());
        assert_eq!(g.queued, 0);
        assert_eq!(g.log.iter().filter(|l| l.contains("you're dead")).count(), 1);
        g.block = None;
        s.tick(&mut g, 615.0, Input::default());
        assert_eq!(g.queued, 1);
    }

    #[test]
    fn blocked_key_save_does_nothing() {
        let mut g = Fake { block: Some("you're wanted"), ..Fake::default() };
        let mut s = Saver::new(cfg(), 0.0, 0);
        s.tick(&mut g, 1.0, Input { save: true });
        assert_eq!(g.queued, 0);
        assert!(g.notes[0].contains("wanted"));
    }

    #[test]
    fn no_second_save_while_watching() {
        let mut g = Fake::default();
        let mut s = Saver::new(cfg(), 0.0, 0);
        s.tick(&mut g, 1.0, Input { save: true });
        s.tick(&mut g, 2.0, Input { save: true });
        assert_eq!(g.queued, 1);
        assert!(g.notes[0].contains("still finishing"));
    }

    #[test]
    fn unchanged_save_folder_does_not_advance_slot() {
        let mut g = Fake { wrote: Some(false), ..Fake::default() };
        let mut s = Saver::new(cfg(), 0.0, 0);
        s.tick(&mut g, 1.0, Input { save: true });
        s.tick(&mut g, 6.0, Input::default());
        assert_eq!(s.slot(), 0);
        assert!(g.kept.is_empty());
        assert!(g.log.iter().any(|l| l.contains("didn't change")));
    }

    #[test]
    fn interval_off_never_autosaves() {
        let mut g = Fake::default();
        let mut s = Saver::new(Config { interval_min: 0, ..cfg() }, 0.0, 0);
        s.tick(&mut g, 99999.0, Input::default());
        assert_eq!(g.queued, 0);
    }

    #[test]
    fn remembered_slot_past_smaller_rotation_starts_over() {
        let s = Saver::new(Config { slots: 2, ..cfg() }, 0.0, 4);
        assert_eq!(s.slot(), 0);
    }
}
