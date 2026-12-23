# Changelog

## 1.0.0-rc.6

First public release.

- The warning screen no longer leaves parts of itself behind when the game
  continues.

## 1.0.0-rc.5

- On Pickles, games set to Auto show the warnings at five minutes and one minute
  on the screen. The game pauses for a moment and then continues by itself.
- A LeoLock screen that hangs is closed after a few seconds.

## 1.0.0-rc.4

- The panel says when a game has a limit but no permission to save and exit.
  Such games show Limit only.
- Turning a game on now asks about save and exit next, as a separate question.
- Extra button presses no longer confirm the next page.

## 1.0.0-rc.3

- RetroArch closes after the save. By default it needs a second quit command.
- Play time counts for RetroArch games whose checksum starts with a zero.
- Opening the menu or pausing when time is up only delays save and exit.
- Switching games from the Pickles menu works for games with a limit.
- Play time on Pickles no longer falls behind the real time.
- A clock reset no longer locks the PIN page for longer than 30 seconds.
- Names with an apostrophe, `#`, `~` or `%` work. A save or picture next to a game
  no longer hides it. Manage games names the games it cannot limit.
- Auto returns to Limit only when the game file changes.
- Older backups rotate. The first set for each game is always kept.
- The icon shows a lion in themes that paint icons in one color.

Earlier versions were private test builds.
