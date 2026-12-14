<p align="center"><img src="assets/logo.svg" alt="ViceSave"></p>

# ViceSave

A lightweight hotkey-save and autosave plugin (`ViceSave.asi`) for GTA VI via ViceHook.

- **Hotkey save:** Press **Page Down** at any time to save.
- **Automatic saves:** Saves in the background every 10 minutes by default.
- **Rotating slots:** Keeps your last 3 saves (configurable up to 10) so you can always roll back.
- **Player-save protection:** Never overwrites a save you created yourself.

Compatible with **larp**, **larp-amd**, **GIMZZY's build**, **Nerr**, **Vodka**, and **MiniXS**. Works with or without **Kerosene** (the release zip bundles ViceHook and its loader).

> [!WARNING]
> **Early release — not yet verified in-game.** Back up your save folder before trying it, and test on a save you don't mind losing.

## Installation

Download the latest release zip from **Releases**, extract it to a regular folder (do not run files from inside the zip), and make sure the game is closed. Then pick the option that matches your setup:

| Setup | Steps |
|---|---|
| **Already using Kerosene** | Copy only `mods\ViceSave.asi` into your game's `mods\` folder (next to `Kerosene.asi`). Keep Kerosene's existing `ViceHook.dll` and loader. |
| **larp, larp-amd, or GIMZZY's build** | Drag the extracted `bin\` and `mods\` folders into your game folder (the one containing `series-x.cmd` or `play.cmd`) and merge when prompted. |
| **Nerr, Vodka, MiniXS, or unsure** | Run `install.bat` — it detects your game folder and asks before copying anything. |

> [!NOTE]
> **Read `install.bat` and `install.ps1` in Notepad before running them.** Never run scripts from the internet without inspecting them first. Both scripts require no admin privileges, make no network requests, and prompt before making any changes.

### Manual installation (without `install.bat`)

- **Nerr:** Merge `bin\` and `mods\` into `Nerr-Windows-x64\runtime\` (not `Nerr-Windows-x64\`).
- **Vodka:** Copy `bin\xinput1_4.dll` directly next to `vodka.exe` (not inside a `bin\` subfolder), and copy the `mods\` folder next to `vodka.exe`.
- **MiniXS:** Copy only the contents of `mods\` into `%LOCALAPPDATA%\larp\mods\`. Do not copy `xinput1_4.dll`.

Full step-by-step instructions are also included in [`install/INSTALL.txt`](install/INSTALL.txt).

## First-Time Setup

1. Launch the game. You should see an on-screen notification: **"ViceSave ready: Page Down saves"**.
2. Load a save you don't mind testing on and press **Page Down**.
3. Check the notification:
   - **"saved to slot 1"** — Working! Press **Page Down** two more times to initialize slots 2 and 3.
   - **"that didn't save"** — Press **Page Down** again. ViceSave automatically steps through candidate save operations until one writes to disk, then remembers it in `state.txt`.
   - **"couldn't find a way..."** — Save discovery couldn't find a working op on your build. Open an issue and attach `mods\ViceSave\vicesave.log`.
4. Once your slots are initialized, **Page Down** saves on demand and autosave runs every 10 minutes.

## Safety & Save Protection

- **Smart timing:** ViceSave defers saving while you are dead, wanted, airborne, ragdolling, swimming, on a loading screen, faded out, or switching characters. *(Avoid saving mid-mission, as mission/cutscene detection is not yet available.)*
- **Guard backups:** Before every save, ViceSave snapshots your save folder and copies your own saves to `mods\ViceSave\guard\`.
- **Automatic halt:** Autosave only writes to slots previously initialized by your manual saves. If anything unexpected ever touches a player-created save, autosave disables itself immediately and preserves the backup in `guard\`.

## Configuration

On first launch, ViceSave creates `mods\ViceSave\ViceSave.ini` with defaults:

| Key | Default | Description |
|---|---|---|
| `slots` | `3` | Number of rotating save slots (`1`–`10`). |
| `interval_min` | `10` | Autosave interval in minutes (`0` disables autosave). |
| `save_key` | `PageDown` | Key to trigger a manual save (`F1`–`F24`, `PageDown`, `PageUp`, `Home`, `End`, `Insert`, `Delete`, `Pause`, or hex virtual-key code like `0x22`). |
| `op_key` | `none` | Optional key to manually step to the next candidate save operation. |
| `save_dir` | *(auto)* | Override the game's save folder path if auto-detection fails (supports `%ENV%` variables). |
| `first_op` | `0` | Starting save operation ID for slot discovery (`state.txt` takes precedence once learned). |
| `watch_secs` | `20` | Seconds to monitor and log save status after queuing a save. |

## Files & Troubleshooting

All runtime files live in `mods\ViceSave\`:

- `ViceSave.ini` — Configuration file.
- `vicesave.log` — Detailed log of every save attempt, status code, and error. Attach this when reporting bugs.
- `state.txt` — Persisted slot index and discovered save operation.
- `guard\` — Backups of your player-created saves.

**Common issues:**
- **No "ViceSave ready" banner on startup:** Verify `mods\ViceSave.asi`, `mods\ViceHook.dll`, and the loader (`xinput1_4.dll`) are in the right locations for your setup.
- **"couldn't find the game's save folder":** Manual saves still work, but autosave stays off. Set `save_dir = <path>` in `mods\ViceSave\ViceSave.ini`.
- **Need to restore a save:** Check `mods\ViceSave\guard\` (and any `guard-<date>` folders).

## Uninstall

Delete `mods\ViceSave.asi` and the `mods\ViceSave\` folder. If you are not using Kerosene or another ViceHook mod, you can also delete `mods\ViceHook.dll` and `xinput1_4.dll` (`bin\xinput1_4.dll`, or next to `vodka.exe`).

## Building from Source

See [CONTRIBUTING.md](CONTRIBUTING.md) for build requirements, project layout, and architecture notes.

## License

[MIT](LICENSE)
