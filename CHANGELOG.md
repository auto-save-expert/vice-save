# Changelog

## 0.2.0

Verified in-game on `larp` (game build `1794606036` / Xbox Series `1.0.2.1`).

- **Fixed saving:** Switched from `_QUEUE_SAVEGAME_OPERATION` (which did not write save files to disk on build `1794606036`) to the game's `DO_AUTO_SAVE` native (`0xC558FB942845F764`). Both **Page Down** hotkey saves and timed autosaves now write `SARC0015` on demand (~1.3s per save).
- **Zero-setup autosave:** Works immediately on launch without needing repeated key presses to probe save operations.
- **Rotating backup slots:** Archives each completed save into `mods\ViceSave\slots\slot-1\` .. `slot-N\` (wrapping around `slots`, default 3) while keeping `mods\ViceSave\guard\` protection for manual saves.
- **Faster feedback:** Default `watch_secs` reduced from 20s to 5s, and `ViceSave.ini` comments updated to match `PageDown`.
- **GitHub Actions CI/CD:** Added build and release workflows (`.github/workflows/build.yml`, `.github/workflows/release.yml`) using pinned public ViceHook and MinHook commits.

## 0.1.1

- Saves that the game answers `queued=false` to (but that do write) now move the rotation to the next slot, so repeat presses and autosaves stop reusing one slot. A save that writes nothing is logged.

## 0.1.0

First release. **Not yet run in game:** use it on a save you don't mind losing, and back up your saves.

- Page Down saves; autosave every 10 minutes; 3 rotating save slots (1 to 10 in `ViceSave.ini`).
- Never autosaves over a save you made: it only writes slots Page Down set up, copies your own saves to
  `mods\ViceSave\guard\` before every save, and switches autosave off if anything looks wrong.
- Sets itself up: finds the save folder, and the first presses find the game's way of saving.
- Works on larp, larp-amd, GIMZZY's build, Nerr, Vodka and MiniXS, with or without Kerosene. Brings its own
  ViceHook and loader, built from pinned sources.
- `install.bat` finds the game and asks before changing anything. Read it before you run it.
