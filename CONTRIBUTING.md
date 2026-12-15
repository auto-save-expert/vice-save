# Contributing

## Build

```sh
cargo test
ci/build.sh dist/vicesave.zip
```

Requires Rust, `cargo-xwin`, `clang`, `lld`, `llvm`, and `zip`. ViceHook and MinHook are fetched from their pinned commits (override with `SRC_REPO`, `VICEHOOK_REPO`, or `MINHOOK_REPO`).

## Layout

```
src/
├── lib.rs       entry point: settings, keys, save folder, frame loop
├── config.rs    ViceSave.ini parsing and defaults
├── saver.rs     per-frame state machine: save op discovery, slots, autosave, safety
├── guard.rs     protects player-created saves from autosave overwrites
├── locate.rs    finds the save folder across supported launchers/layers
├── game.rs      Windows implementation of saver::Game
└── hook.rs      ViceHook exports and native IDs

install/         install.bat, install.ps1, INSTALL.txt

ci/
├── build.sh            builds the release zip
├── build-vicehook.sh   cross-builds ViceHook.dll and xinput1_4.dll from pinned commits
└── patches/            Vodka loader patch
```

## Guidelines

- Keep game interaction behind the `Game` trait (`src/saver.rs`) so behavior can be tested with the fake game implementation.
- Autosave must never overwrite a player's own save. `src/guard.rs` enforces this—keep all guard tests passing.
- `ViceHook.dll` and its loader are built from pinned commits (`ci/build-vicehook.sh`) plus the pinned Vodka patch. Never commit prebuilt binaries. Only bump a pin after reviewing the diff.
- Supported launchers claim most F-keys; check any default keybinding against all of them before changing it.
- Native IDs come from ViceHook's `natives.h`. Keep the confidence note beside each ID in `src/hook.rs` and update it once verified in game.

## How it works

- **Finding the save native:** The save native's operation argument is not fixed across builds. While unproven, each manual save targets slot 1 with `first_op`; if the save folder does not change, the next press tries `first_op + 1` (up to 31). Once a working value is found, it is persisted in `state.txt`, and slot `k` uses `first_op + k`.
- **Save folder discovery:** Searches for `7952987A\saves` beside or above the `mods` folder, in `%APPDATA%\GimzzyLarp`, in `%LOCALAPPDATA%\larp`, and finally under `%APPDATA%` / `%LOCALAPPDATA%` (picking the newest). Can be overridden with `save_dir` in `ViceSave.ini`.
- **Save guard:** Every save is bracketed by save-folder snapshots. A manual save claims the files it writes for its op. Autosave only writes to ops whose files have not been modified since ViceSave last wrote them. Player files are backed up to `mods\ViceSave\guard\` before every save; if an autosave ever touches a player file, autosave halts immediately and preserves the backup.
- **Safety checks:** Skips saving while dead, wanted, airborne, ragdolling, swimming, loading, faded out, or switching characters. Mission and cutscene checks are not yet available on this build.
