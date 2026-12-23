# Architecture

LeoLock consists of two programs and one launch script per game.

| Part | Job |
| --- | --- |
| `panel` | Settings and warning screens. SDL2, dynamically linked |
| `leolock` | The worker. Counts time, warns, saves and exits. Small static binary |
| Launch script | Starts the worker instead of the emulator for one game |

The worker does not need the display library. It keeps counting if a screen fails.

## Source files

| File | Content |
| --- | --- |
| `src/main.rs` | Worker loop and command line |
| `src/tracker.rs` | Turns the emulator's play counter into play time |
| `src/quota.rs`, `src/storage.rs` | Limits, extra time and the usage file |
| `src/pickles.rs`, `src/retroarch.rs` | Read the status of the emulator |
| `src/warnings.rs`, `src/notice.rs` | Sounds, and the warning screen over a paused game |
| `src/exit.rs` | Permission, backups, save and exit |
| `src/collection.rs` | Finds games and creates the launch scripts |
| `src/panel/` | Settings screens, PIN and drawing |
| `src/diagnostics.rs` | Session log |
| `src/trial.rs`, `src/native.rs` | Test cartridges and script installation |

## Starting a game

muOS looks for a script with the name of the game in `/opt/muos/share/info/override`
before it starts an emulator. The panel writes one script for each game that a
parent turns on. It never overwrites or removes a script it does not recognize.

The script checks that the game still uses the expected core, and picks Pickles or
RetroArch from muOS' own assignment. It then starts the worker, which starts the
normal muOS launcher and waits for it. If time is already up, the worker shows the
break screen instead. The worker returns the launcher's exit code, because Pickles
uses code 64 to ask for another game.

If the worker, the limits or the `data` folder are missing, or a file named `DISABLE`
exists there, the script starts the game directly.

## Counting time

The worker checks the emulator once a second.

- **Pickles** publishes its state in `/run/muos/pickles/now.json`. Time counts when the
  game, folder and core match, the file is recent, no menu is open, the game is not
  paused and the play counter advances.
- **RetroArch** answers status requests on the local UDP port 55355. Time counts
  between matching replies that say the game is playing.

Play time never exceeds the monotonic clock, which stops during sleep. Long gaps,
jumps and the interval across midnight are dropped. Time is stored per local date in
`usage.json`, every 30 counted seconds and when play stops. Files are written to a
temporary file, synced and renamed. If a write fails, counting continues in memory
and the write is repeated.

## Warnings

Warnings run outside the counting loop. All games get a sound. RetroArch also shows a
text. Pickles cannot show text for other programs, so `src/notice.rs` does this for
games with save and exit permission:

1. Send `pause` and wait until Pickles confirms it.
2. Copy the screen memory once two reads are equal. Without a copy, stop here.
3. Show the LeoLock page. Close it after six seconds if it hangs.
4. Write the copy back. Otherwise parts of the page stay visible.
5. Send `resume` until Pickles confirms it, for up to 30 seconds.

## Save and exit

A parent allows this per game. The permission stores the path, size, time and
CRC32 of the game file and ends when the file changes.

1. Copy the existing states to `data/backups` and read the copies back.
2. Request a save, on Pickles through its control pipe and on RetroArch through the
   standard input of the process that LeoLock started.
3. Wait for a new state and check its structure. On Pickles also check the checksum,
   the core and the game.
4. Only then ask the emulator to quit. RetroArch gets a second request after one
   second if it is still open.

If something does not match, the game keeps running. LeoLock tries again after 5 to 60
seconds and requests at most three saves per session. It never kills an emulator. The
checks cannot prove that a core can load the state.

The first backup of each game is kept. Later ones go to `recent`, which holds the ten
newest versions of each file.

## Security

The PIN is stored as a salted Argon2id hash. Three wrong attempts cause a delay of 30
seconds. The PIN protects the settings screen only. Anyone who can edit the card or
change the clock can get around the limits. LeoLock does not use the network. The
only socket is the local one for RetroArch.
