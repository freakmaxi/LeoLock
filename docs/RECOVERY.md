# Recovery and uninstall

Everything LeoLock stores is in `MUOS/application/LeoLock/data` on the SD card. Shut the
device down before you take the card out, and make a copy of that folder first.

## Play without limits

Create an empty file named `DISABLE` in the `data` folder. Games then start as if LeoLock
was not there. Delete the file to use the limits again.

## Forgotten PIN

Move `pin.json` out of the `data` folder. Open LeoLock and choose a new PIN right away,
because until then anyone can set one. Limits and usage stay.

## A game does not start

LeoLock refuses to guess the emulator. If you assigned another core to the game, moved it
or renamed it, turn it **Off** in Manage games and on again.

**Conflict** in the list means that another script with the same name exists. LeoLock does
not change it. The script is in `/opt/muos/share/info/override` on the device.

## Restore a save state

LeoLock copies existing states before it saves. They are in `data/backups`, in a folder
named after the checksum of the game file, then `pickles` or `retroarch`. The first set is
directly in that folder, later ones are in `recent`. Each file name starts with a
checksum and a dash, followed by the original name.

1. Shut down and copy the current states to your computer.
2. Choose the files you want. Files with nearly the same time belong together.
3. Copy them back without the checksum and the dash at the start of the name. On Pickles,
   always restore `states.ini` together with the states of the same set.

| Emulator | Folder on the card |
| --- | --- |
| Pickles | `MUOS/pickles/state/CORE/SYSTEM/GAME` |
| RetroArch | `MUOS/save/state/CORE` |

## Uninstall

1. Open **Manage games** and turn every game **Off**. This removes the launch scripts
   from the device.
2. Shut down. Copy `data/backups` if you want to keep the old save states.
3. Delete `MUOS/application/LeoLock` and the LeoLock file in `ARCHIVE`.

If you deleted the folder first, the games still start, because the scripts fall back to
the normal launcher. To remove the scripts, install LeoLock again and follow the steps
above.
