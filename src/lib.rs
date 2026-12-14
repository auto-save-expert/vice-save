//! ViceSave.asi: saves the game on a key, or on a timer, rotating through a few save slots. A ViceHook
//! plugin, loaded beside ViceHook.dll like Kerosene.asi, so it runs under larp.
//!
//! Files live in `ViceSave\` beside the .asi: `ViceSave.ini` (written with defaults on first start),
//! `state.txt` (the next slot) and `vicesave.log` (every save request and status code).
//!
//! The platform-free parts (`config`, `guard`, `locate`, `saver`) build and test on any machine; `hook`, `game` and the entry
//! point are Windows only.

pub mod config;
pub mod guard;
pub mod locate;
pub mod saver;

#[cfg(windows)]
mod game;
#[cfg(windows)]
mod hook;

#[cfg(windows)]
mod entry {
    use crate::config::{self, key_name};
    use crate::game::{expand, read_state, VhGame};
    use crate::guard::Guard;
    use crate::locate;
    use crate::hook;
    use crate::saver::{Game, Input, Saver};
    use std::ffi::c_void;
    use std::fs::OpenOptions;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
    use std::time::Instant;

    static MODULE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    static SAVE_KEY: AtomicU32 = AtomicU32::new(0);
    static OP_KEY: AtomicU32 = AtomicU32::new(0);
    static SAVE_PRESSED: AtomicBool = AtomicBool::new(false);
    static OP_PRESSED: AtomicBool = AtomicBool::new(false);

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleFileNameW(module: *mut c_void, buf: *mut u16, size: u32) -> u32;
    }

    /// `<folder of ViceSave.asi>\ViceSave\`
    fn data_dir() -> Option<PathBuf> {
        let mut buf = vec![0u16; 32_768];
        let n = unsafe { GetModuleFileNameW(MODULE.load(Ordering::Relaxed), buf.as_mut_ptr(), buf.len() as u32) };
        if n == 0 {
            return None;
        }
        let asi = PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]));
        Some(asi.parent()?.join("ViceSave"))
    }

    fn idle() -> ! {
        loop {
            hook::wait(1000);
        }
    }

    /// Key presses arrive here on the script thread; the main loop picks them up on its next frame.
    extern "C" fn on_key(vk: u32, _: u16, _: u8, _: i32, alt: i32, was_down: i32, up_now: i32) {
        if up_now != 0 || was_down != 0 || alt != 0 {
            return;
        }
        if vk == SAVE_KEY.load(Ordering::Relaxed) {
            SAVE_PRESSED.store(true, Ordering::Relaxed);
        } else if vk != 0 && vk == OP_KEY.load(Ordering::Relaxed) {
            OP_PRESSED.store(true, Ordering::Relaxed);
        }
    }

    extern "C" fn script_main() {
        let Some(dir) = data_dir() else { idle() };
        let _ = std::fs::create_dir_all(&dir);
        let ini = dir.join("ViceSave.ini");
        if !ini.exists() {
            let _ = std::fs::write(&ini, config::DEFAULT_INI);
        }
        let (cfg, problems) = config::parse(&std::fs::read_to_string(&ini).unwrap_or_default());
        let log = OpenOptions::new().create(true).append(true).open(dir.join("vicesave.log")).ok();
        let state = dir.join("state.txt");
        let mut st = read_state(&state);
        let (save_dir, found) = if cfg.save_dir.is_empty() {
            let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
            let asi_dir = dir.parent().map(PathBuf::from).unwrap_or_default();
            let (ad, lad) = (env("APPDATA"), env("LOCALAPPDATA"));
            let (all, pick) = locate::find_with(
                &locate::roots(&asi_dir, ad.as_deref(), lad.as_deref()),
                &locate::wide_roots(ad.as_deref(), lad.as_deref()),
            );
            (pick, all)
        } else {
            (Some(PathBuf::from(expand(&cfg.save_dir))), Vec::new())
        };
        let save_dir_ok = save_dir.as_ref().is_some_and(|d| d.is_dir());
        let halted = st.ledger.halted.clone();
        let ledger = std::mem::take(&mut st.ledger);
        let learned = st.learned;
        let next_slot = st.next_slot;
        let guard = Guard::new(save_dir.clone().filter(|_| save_dir_ok), dir.clone(), ledger);
        let mut g = VhGame::new(log, state, st, guard);

        g.log(&format!(
            "--- ViceSave {} on game build {}",
            env!("CARGO_PKG_VERSION"),
            unsafe { hook::getGameVersion() }
        ));
        for p in &problems {
            g.log(&format!("ViceSave.ini {p}"));
        }
        let missing = hook::missing(&hook::need::ALL);
        if !missing.is_empty() {
            g.log(&format!("this game build lacks {}: ViceSave stays off", missing.join(" ")));
            g.notify("ViceSave: this game build lacks the save natives, see vicesave.log");
            idle()
        }
        let skipped = hook::missing(&hook::check::ALL);
        if !skipped.is_empty() {
            g.log(&format!("safety checks skipped, the game lacks: {}", skipped.join(" ")));
        }

        if found.len() > 1 {
            let list: Vec<String> = found.iter().map(|p| p.display().to_string()).collect();
            g.log(&format!("found more than one save folder, using the newest: {}", list.join(", ")));
        }
        match &save_dir {
            None => {
                g.log("no save folder found (set save_dir in ViceSave.ini): autosave stays off");
                g.notify("ViceSave: couldn't find the game's save folder, so autosave is off. See vicesave.log");
            }
            Some(d) if !save_dir_ok => g.log(&format!("save_dir {} isn't a folder: autosave stays off", d.display())),
            Some(d) => g.log(&format!("watching {}", d.display())),
        }
        if let Some(h) = &halted {
            g.log(&format!("autosave is halted: {h}"));
        }

        let t0 = Instant::now();
        let mut s = Saver::new(cfg.clone(), 0.0, next_slot, learned);
        g.notify(&format!("ViceSave ready: {} saves", key_name(cfg.save_key)));
        g.log(&format!(
            "{} slots, next is slot {} (op {}); save key {}, op key {}, autosave {}",
            cfg.slots,
            s.slot() + 1,
            s.op(),
            key_name(cfg.save_key),
            if cfg.op_key == 0 { "off".into() } else { key_name(cfg.op_key) },
            if cfg.interval_min == 0 { "off".into() } else { format!("every {} min", cfg.interval_min) }
        ));
        SAVE_KEY.store(cfg.save_key, Ordering::Relaxed);
        OP_KEY.store(cfg.op_key, Ordering::Relaxed);
        unsafe { hook::keyboardHandlerRegister(on_key) };

        loop {
            hook::wait(0);
            let input = Input {
                save: SAVE_PRESSED.swap(false, Ordering::Relaxed),
                step_op: OP_PRESSED.swap(false, Ordering::Relaxed),
            };
            let now = t0.elapsed().as_secs_f64();
            if let Err(p) = catch_unwind(AssertUnwindSafe(|| s.tick(&mut g, now, input))) {
                let msg = p
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| p.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                g.log(&format!("internal error, ViceSave stops: {msg}"));
                g.notify("ViceSave stopped after an internal error, see vicesave.log");
                unsafe { hook::keyboardHandlerUnregister(on_key) };
                idle()
            }
        }
    }

    #[no_mangle]
    pub extern "system" fn DllMain(module: *mut c_void, reason: u32, _: *mut c_void) -> i32 {
        const ATTACH: u32 = 1;
        const DETACH: u32 = 0;
        match reason {
            ATTACH => {
                MODULE.store(module, Ordering::Relaxed);
                unsafe { hook::scriptRegister(module, script_main) };
            }
            DETACH => unsafe {
                hook::keyboardHandlerUnregister(on_key);
                hook::scriptUnregister(module);
            },
            _ => {}
        }
        1
    }
}
