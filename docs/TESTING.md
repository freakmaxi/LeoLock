# Testing

The commands for the automated tests are in [Development](DEVELOPMENT.md). This page is
for tests on a device.

## Before you start

- Back up the card. Test with a game whose saves you can lose.
- Stay with the device. If a check fails, save and exit yourself.
- Keep the logs from `MUOS/application/LeoLock/data`: `diagnostic.log`, `panel.log` and
  `sessions.log`. Never share `pin.json`.

## Checklist

**Settings**

- The PIN page appears without pressing a button. Three wrong PINs cause a delay.
- Weekly limits and extra time are still there after a restart.
- Turning on a game asks about save and exit as a second question.

**Counting**

- Play for a few minutes. Open the menu, pause and let the device sleep for a while.
  Only active play may use up time.
- The time left is the same for all games with a limit, also after a restart.

**Warnings**

- At five minutes and at one minute there is a sound. On Pickles, a game set to Auto
  pauses, shows the lion and continues.
- Nothing of the lion screen stays visible, also in the borders. Picture, sound and
  buttons work normally.
- Press buttons, open the menu and press Power during the warning. The game must never
  stay frozen.

**When time is up**

- Auto: the game saves, closes and shows the break screen. Add time, start the game and
  load the save. It continues at the same place.
- Limit only: the game keeps running until you exit.
- Open the menu just before the time is up, wait and close it. The exit follows.
- The game cannot be started again from Explore, History or a collection. Games without a
  limit still start.

**Recovery**

- A file named `DISABLE` in `data` lets all games start.
- Turning a game Off removes its limit.

## Results

All results are from one Anbernic RG28XX with muOS 2606.0 Andromeda, Pickles, mGBA and one
GBA game, on 2026-12-23.

| Check | Result |
| --- | --- |
| Counting | Passed. 314 of 314 seconds in rc.4, 166 of 167 in rc.3 |
| Warnings at five minutes, one minute and zero | Logged in rc.4. Nobody has confirmed the sound yet |
| Warning screen | Passed in rc.6. In rc.5 parts of it stayed visible |
| Save and exit | Passed in rc.4, about three seconds after the time was up |
| Save and backup files | Passed the file checks on the computer |
| Start after the time is up | Refused |
| Update from rc.3 to rc.4 | Usage and limits were kept |

RetroArch was only tested with a simulated emulator.

## Open checks

- Listen for the warning sounds.
- Load the Quick Save on the device after an automatic exit.
- Buttons, menu and Power during a warning.
- Open the menu as time runs out, then close it.
- Any game on RetroArch, including its version and settings on the device.
- Game Boy, Game Boy Color and SNES games.
- Switch to another game from the Pickles menu.
- Compare 30 minutes of play with a stopwatch.
- A game with an apostrophe in its name, from Explore, History and a collection.
- Replace a game file. The panel must show Limit only.
- Other devices and muOS versions.
