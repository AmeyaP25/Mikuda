# Linux

Phase N9. X11 first, then Wayland. The old version was never tried on Linux by us.

## 1. Which kind of desktop is it

- Modern Linux desktops often use Wayland and run X11 beside it. Both can look present, and old settings can point to one that is gone.
- So **check which one answers**; do not only read the settings. Connecting to an X11 server and leaving again can make it restart, so first look for its running process.
- Order: what the user chose, then what is found, then a remembered answer, then ask.
- Never ask inside the tool server: its input is not a person.
- With no desktop at all, talking still works. Say that the screen cannot be used.

## 2. X11

- Pictures through shared memory, with the slow way as a backup.
- Mouse and keys through the test extension. Its own virtual devices show which input is ours. Anything unknown counts as the user.
- Devices can be plugged in while running. Read the list again then.
- **Typing other languages:** X11 sends keys, not letters. A letter that is not on the keyboard must be put on an unused key for a moment. Give the app time to notice (about 34 ms) before changing it again, or it types the wrong letter. Put everything back afterwards, but not if the user changed the layout meanwhile.
- See-through windows need a "compositor". Without one the cloud would have a black box: cut the window to its shape.
- Other windows can land on top. Raise ours again when that happens, but do not react to our own changes, or it never ends.
- After hiding our windows, wait about 34 ms before the picture.

## 3. Wayland

Wayland does not let programs watch or control everything, and every desktop differs.

| Desktop | Picture |
|---|---|
| KDE Plasma | Its own screenshot service. Needs our program registered as an app first |
| Sway, Hyprland and the like | A small helper program called `grim` |
| GNOME | To look into in N9: the "portal", which asks the user |

- **The user's takeover cannot be seen** by a normal program. So on Wayland Mikuda can look and talk, but **not act**, until there is a safe way. Check the newer portals for input and remote control in N9.
- Apps that still use X11 can be controlled. Say clearly that the others cannot.
- A screenshot is private: if it must be a file, put it where only this user can read it, and delete it at once.
- Helper programs can hang. Give them a time limit, read all their output, and clean them up.
- Screens may have scaling like 1.25, and rounding can make them overlap by a pixel.

## 4. Sound

Use the same sound library as on Windows and Mac if it works. The old version used two small helper programs.

## 5. Needs its own Linux version

Open windows, selected files, trash, undo, clock times for reminders, talk key, app list, voice library and one-at-a-time.

## 6. How to test

GitHub can run the X11 parts on a pretend screen. A person must try X11, KDE and GNOME: two screens, takeover, Esc twice, Confirm, typing বাংলা, voice.
