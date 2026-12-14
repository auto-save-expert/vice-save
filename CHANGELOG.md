# Changelog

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
