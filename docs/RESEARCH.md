# Platform notes

What LeoLock relies on in muOS 2606.0 Andromeda, and where it comes from. Most of it was
read in the source code of [muOS internal](https://github.com/MustardOS/internal/tree/2606.0_Andromeda),
[muOS frontend](https://github.com/MustardOS/frontend/tree/2606.0_Andromeda) and
[RetroArch](https://github.com/libretro/RetroArch). No code was copied. Check these points
before you support another version.

## Starting games

- `script/mux/launch.sh` looks for a script in `/opt/muos/share/info/override`, first with
  the name of the game, then of the core, then of the folder. It passes the name, the
  core and the full path.
- `mu-general.sh` starts Pickles, `lr-general.sh` starts RetroArch. The name of the core
  does not say which one is used. LeoLock reads lines two and six of the game's file in
  `/opt/muos/share/info/content`.
- The launcher's exit code matters. Pickles returns 64 to switch to another game.
- muOS also counts refused starts as activity, so its own play time is not usable.

## Pickles

- `retro/core/remote.c` publishes `/run/muos/pickles/now.json` about once a second and on
  every change. It reads commands from `/run/muos/pickles/control` about every 8 ms.
- While its menu is open, Pickles ignores every command except `quit`.
- `pause` and `resume` set a state, so repeating them is harmless. Opening the menu also
  ends a pause.
- There is no command to show text. `/run/muos/notify` only works in the muOS menus.
- `quicksave` reports success before the file is complete. The state file and `states.ini`
  have to be checked. The checksum in `states.ini` is that of the ZIP file, not of the
  game inside.
- `quit` can also write an Auto Save.

## Display

- While Pickles is paused, another SDL program is visible on the RG28XX.
- Pickles draws the whole picture in every frame. Still, parts of another program's screen
  stayed until the game changed that area. The graphics chip or its driver probably skips
  unchanged areas. Restoring the old content of `/dev/fb0` solved it.
- A single frame can get lost when the display changes hands, so the panel draws
  repeatedly.
- Themes can paint list icons in one color. Only transparent areas keep a shape visible.

## RetroArch

- `GET_STATUS` and `SHOW_MSG` use UDP port 55355, which the muOS configuration enables.
- Versions 1.19.1 to 1.22.0 print the checksum without leading zeros. The current
  development version prints none.
- `QUIT` acts like the quit hotkey. With `quit_press_twice`, which is on by default, it
  needs a second one within three seconds.

Unknown: the RetroArch version on the device, its effective settings and its status while
the menu is open.

## Not used

- **User init scripts.** Turning them on starts every script in the init folder.
- **Grabbing the input or stopping processes.** Other parental lock projects do this. If
  they fail before the release, the device looks frozen.
