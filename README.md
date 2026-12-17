```text
 __     ___           ____
 \ \   / (_) ___ ___ / ___|  __ ___   _____
  \ \ / /| |/ __/ _ \\___ \ / _` \ \ / / _ \
   \ V / | | (_|  __/ ___) | (_| |\ V /  __/
    \_/  |_|\___\___|____/ \__,_| \_/ \___|
```

# ViceSave

A simple hotkey-save and autosave plugin for GTA VI.

## Why?

GTA VI already has autosave, but it only triggers on hardcoded in-game events. If you're exploring or messing around and the game crashes, you can lose a lot of progress. ViceSave fixes that by letting you save on demand with a hotkey and automatically saving on a regular timer.

## Features

- **Hotkey save:** Press **Page Down** at any time to save.
- **Autosave:** Automatically saves every 10 minutes while playing.
- **Rotating backups:** Keeps copies of your last 3 saves (configurable up to 10) in `mods\ViceSave\slots\`.
- **Safe by default:** Leaves your manual saves untouched and waits if you are dead, wanted, in the air, swimming, or on a loading screen.

Works with **larp**, **larp-amd**, **GIMZZY's build**, **Nerr**, **Vodka**, and **MiniXS**, with or without **Kerosene**.

## Installation

1. Close the game.
2. Download the latest zip from [Releases](https://github.com/auto-save-expert/vice-save/releases) and extract it to a regular folder.
3. Choose the option for your setup:

| Setup | What to do |
|---|---|
| **Already using Kerosene** | Copy `mods\ViceSave.asi` into your game's `mods\` folder (next to `Kerosene.asi`). |
| **larp, larp-amd, or GIMZZY's build** | Copy the `bin\` and `mods\` folders into your game folder and merge when prompted. |
| **Nerr, Vodka, MiniXS, or unsure** | Run `install.bat` — it detects your game folder and asks before copying anything. |

### Manual install (other launchers)

- **Nerr:** Merge `bin\` and `mods\` into `Nerr-Windows-x64\runtime\`.
- **Vodka:** Copy `bin\xinput1_4.dll` and the `mods\` folder next to `vodka.exe`.
- **MiniXS:** Copy the contents of `mods\` into `%LOCALAPPDATA%\larp\mods\` (do not copy `xinput1_4.dll`).

## Usage

- Start the game. You will see **"ViceSave ready: Page Down saves"** once loaded in.
- Press **Page Down** whenever you want to save.
- Autosave runs every 10 minutes automatically.

## Configuration

Settings live in `mods\ViceSave\ViceSave.ini` (created on first run):

| Setting | Default | What it does |
|---|---|---|
| `slots` | `3` | Number of backup copies to keep (`1`–`10`). |
| `interval_min` | `10` | Minutes between autosaves (`0` turns autosave off). |
| `save_key` | `PageDown` | Key to save on demand (`F1`–`F24`, `PageDown`, `PageUp`, `Home`, `End`, `Insert`, `Delete`, `Pause`, or hex key code). |
| `save_dir` | *(auto)* | Optional custom path to your save folder if auto-detection doesn't find it. |
| `watch_secs` | `5` | Seconds to wait for the save to finish before archiving a backup copy. |

## Restoring a Backup

Close the game and copy the save folder from `mods\ViceSave\slots\slot-1\` (or `slot-2`, `slot-3`, etc.) back into your game's `saves\` folder.

## Uninstall

Delete `mods\ViceSave.asi` and the `mods\ViceSave\` folder.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md) for build instructions.

## License

[MIT](LICENSE)
