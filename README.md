<div align="center">

<img src="assets/grid.png" alt="LeoLock lion" width="120">

# LeoLock

**Daily play time limits for kids on muOS handhelds**

[![Release](https://img.shields.io/github/v/release/freakmaxi/LeoLock?include_prereleases)](https://github.com/freakmaxi/LeoLock/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

</div>

LeoLock gives your child a daily amount of play time on a retro handheld. It
warns before the time is up, then saves the game, closes it and says that it is
time for a break. You set everything on the device, behind a PIN.

| Today | Weekly limits |
| :---: | :---: |
| ![Remaining time and the menu](assets/screens/today.png) | ![One limit for each day](assets/screens/weekly.png) |
| **Warning during a game** | **When time is up** |
| ![5 minutes left](assets/screens/warning.png) | ![Time for a break](assets/screens/break.png) |

## Features

- **A limit for each weekday**, shared by all the games you choose
- **Extra time** for today: 5, 15 or 30 minutes
- **Warnings** at five minutes and at one minute
- **Save and exit** when time is up, if you allow it for that game
- **Fair counting:** the emulator menu, pauses and sleep do not use up time
- **Backups** of existing save states before LeoLock saves
- **Offline:** no account, no network, no tracking

## Does it work on my device?

LeoLock is a **release candidate**. It has been tested on one device so far.

| | Tested on the device | Should work, not tested on a device |
| --- | --- | --- |
| Handheld | Anbernic RG28XX | |
| muOS | 2606.0 Andromeda | |
| Emulator | Pickles | RetroArch, only simulated |
| System | Game Boy Advance (mGBA) | Game Boy and Game Boy Color (Gambatte), SNES (Snes9x) |

Other handhelds and muOS versions are untested and may not work. Games must be
`.gb`, `.gbc`, `.gba`, `.sfc`, `.smc` or `.zip` files directly inside `ROMS/gb`,
`ROMS/gbc`, `ROMS/gba` or `ROMS/snes` on the first SD card.

Did you try something else? Please [open an issue](https://github.com/freakmaxi/LeoLock/issues)
and tell us how it went.

## Install

1. **Back up your saves.**
2. Download the `.muxapp` file from [Releases](https://github.com/freakmaxi/LeoLock/releases).
3. Copy it into the `ARCHIVE` folder on the SD card.
4. On the device, open **Archive Manager** and install it.
5. Open **Applications → LeoLock** and choose a four-digit PIN.

To update, install the new file the same way. Your settings stay.

## Set it up

1. **Weekly limits:** choose the minutes for each day. Every day starts at 60.
2. **Manage games:** select a game and press **A** to turn on its limit.
3. LeoLock then asks if it may **save and exit** that game when time is up.

Each game shows its state in the list:

| State | At the end of the play time |
| --- | --- |
| **Auto** | The game is saved and closed |
| **Limit only** | The game keeps running, but cannot be started again today |
| **Off** | Nothing, the game has no limit |

Press **Right** on a game to allow or stop save and exit later.

Play a short round yourself before you hand the device over. Set a small limit
and check that your game saves, closes and continues where it stopped.

## Good to know

- **Save states can be replaced.** On Pickles, LeoLock uses Quick Save, and
  Pickles may update Auto Save when it closes. On RetroArch it saves to a new
  slot. It copies the existing states to `data/backups` first.
- **LeoLock never forces a game to close.** If it cannot verify the save, the
  game keeps running and your child has to exit.
- **On Pickles the warning pauses the game** for a moment and then continues.
  This needs **Auto**. Games with **Limit only** just play a sound.
- **It is a helper, not a lock.** Games you did not turn on have no limit.
  Changing the date on the device starts a new day, and anyone who can take
  out the SD card can remove LeoLock.

## Help

LeoLock keeps its data on the SD card in `MUOS/application/LeoLock/data`. Shut
the device down before you take the card out.

| Problem | Solution |
| --- | --- |
| A game does not start | If you changed its emulator, turn the game **Off** in Manage games and on again |
| You need to play without limits | Put an empty file named `DISABLE` into `data`. Remove it to use the limits again |
| Forgotten PIN | Move `pin.json` out of `data`, then open LeoLock and choose a new PIN |
| A game stays paused after a warning | Open and close the Pickles menu |
| A game did not save and exit | Check that it shows **Auto**, then look at `diagnostic.log` in `data` |

**Uninstall:** turn every game **Off** in Manage games first. Then shut down and
delete `MUOS/application/LeoLock` from the card. Copy `data/backups` first if you
want to keep the old save states. See [Recovery](docs/RECOVERY.md) for details,
also on how to restore a save state.

**Reporting a bug:** please add your device, muOS version, emulator and
`diagnostic.log`. The log contains game names. Never share `pin.json`.

## How it works

LeoLock adds a small launch script for each game you turn on. The script starts
a worker that runs next to the emulator, reads its status once a second and
counts the time in active play. There is no background service, and the files that
come with muOS stay as they are. The settings screen is a separate program, so the worker stays small.
[Architecture](docs/ARCHITECTURE.md) has the details.

## Contributing

Bug reports, test results from other devices and pull requests are welcome.

LeoLock is written in Rust. You need Rust 1.93 and SDL2:

```sh
cargo fetch --locked
cargo fmt --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo test --locked --all-features
```

On a Mac with Homebrew, run `export LIBRARY_PATH=/opt/homebrew/lib` first. Read
[Development](docs/DEVELOPMENT.md) for the project rules and to build the package.
Please add a test for each change, and never test on a card without a backup.

## License

LeoLock is available under the [MIT License](LICENSE). The font is
[Atkinson Hyperlegible](https://www.brailleinstitute.org/freefont/) by the Braille
Institute, under the [SIL Open Font License](assets/OFL.txt). Each package includes
the licenses of the libraries it uses.

LeoLock is an independent project. It is not affiliated with MustardOS or Anbernic,
and it does not include any games.
