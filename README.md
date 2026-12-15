<p align="center"><img src="assets/logo.svg" alt="ViceSave"></p>

# ViceSave

A lightweight hotkey-save and autosave plugin (`ViceSave.asi`) for GTA VI via ViceHook.

- **Hotkey save:** Press **Page Down** at any time to save immediately.
- **Automatic saves:** Saves in the background every 10 minutes by default.
- **Rotating backups:** Archives your last 3 saves (configurable up to 10) into `mods\ViceSave\slots\slot-1\` .. `slot-N\` so you can always roll back.
- **Manual-save protection:** Triggers the game's built-in autosave (`SARC0015`) — never touches your manual save slots (`SARC0000`–`SARC0014`), and backs up your manual saves to `mods\ViceSave\guard\` before every save.

Verified in-game on **larp** (game build `1794606036` / Xbox Series `1.0.2.1`). Also compatible with **larp-amd**, **GIMZZY's build**, **Nerr**, **Vodka**, and **MiniXS**. Works with or without **Kerosene** (the release zip bundles ViceHook and its loader).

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

## Usage

1. Launch the game. Once loaded into gameplay, you will see an on-screen notification: **"ViceSave ready: Page Down saves"**.
2. Press **Page Down** at any time to trigger an immediate save. You will see **"ViceSave: saved (slot 1/3)"** once the save finishes writing (~1–2 seconds) and is archived.
3. Automatic saves run every **10 minutes** by default and notify **"ViceSave: autosaved (slot N/3)"**. No initial setup is required.

## Safety & Save Protection

- **Smart timing:** ViceSave defers saving while you are dead, wanted, airborne, ragdolling, swimming, on a loading screen, faded out, or switching characters. *(Avoid saving mid-mission, as mission/cutscene detection is not yet available.)*
- **Manual saves untouched:** ViceSave calls the game's `DO_AUTO_SAVE` native, which only writes to the autosave container (`SARC0015`) and leaves manual save slots untouched.
- **Guard backups & automatic halt:** Before every save, ViceSave snapshots your save folder and copies non-autosave files to `mods\ViceSave\guard\`. If an autosave ever modifies an existing manual save file, autosave disables itself immediately and preserves the pre-save backup in `guard-<timestamp>\`.

## Configuration

On first launch, ViceSave creates `mods\ViceSave\ViceSave.ini` with defaults:

| Key | Default | Description |
|---|---|---|
| `slots` | `3` | Number of rotating backup slots in `mods\ViceSave\slots\` (`1`–`10`). |
| `interval_min` | `10` | Autosave interval in minutes (`0` disables autosave). |
| `save_key` | `PageDown` | Key to trigger a manual save (`F1`–`F24`, `PageDown`, `PageUp`, `Home`, `End`, `Insert`, `Delete`, `Pause`, or hex virtual-key code like `0x22`). |
| `save_dir` | *(auto)* | Override the game's save folder path if auto-detection fails (supports `%ENV%` variables). |
| `watch_secs` | `5` | Seconds to wait for the game to finish writing the save before archiving it. |

## Files & Troubleshooting

All runtime files live in `mods\ViceSave\`:

- `ViceSave.ini` — Configuration file.
- `vicesave.log` — Detailed log of every save attempt and error. Attach this when reporting bugs.
- `state.txt` — Persisted backup slot index (and halt flag, if triggered).
- `slots\slot-1\` .. `slot-N\` — Rotating backup copies of your last `N` ViceSave saves.
- `guard\` — Pre-save backups of your manual saves.

**Common issues:**
- **No "ViceSave ready" banner on startup:** Verify `mods\ViceSave.asi`, `mods\ViceHook.dll`, and the loader (`xinput1_4.dll`) are in the right locations for your setup.
- **"couldn't find the game's save folder":** Manual saves still work, but autosave stays off. Set `save_dir = <path>` in `mods\ViceSave\ViceSave.ini`.
- **Need to roll back to an earlier save:** Close the game and copy the `SARC0015~...` folder from `mods\ViceSave\slots\slot-N\` (or a manual save from `mods\ViceSave\guard\`) back into your game's `7952987A\saves\` folder.

## Uninstall

Delete `mods\ViceSave.asi` and the `mods\ViceSave\` folder. If you are not using Kerosene or another ViceHook mod, you can also delete `mods\ViceHook.dll` and `xinput1_4.dll` (`bin\xinput1_4.dll`, or next to `vodka.exe`).

## Building from Source

See [CONTRIBUTING.md](CONTRIBUTING.md) for build requirements, project layout, and architecture notes.

## License

[MIT](LICENSE)
