# Windows: screen, mouse, keyboard, windows, and the pretend desktop

Phase N2. All Windows work sits behind **one boundary** that Mac and Linux fill in later: take a picture, list monitors, send mouse and keys, watch the user's input, name the front window, let go of everything, and say what is possible here.

## 1. Screens and places

- Use real pixels everywhere inside Mikuda. Turn on "per monitor" display scaling for the threads that need it, not by accident for the whole program.
- The main monitor starts at 0,0. Others can be left of or above it, so **places can be negative**.
- Scaling is the monitor's dots per inch divided by 96: 144 means 150%.
- Keep monitors in a fixed order by their id. Windows can list them in another order without anything having changed.
- A place between two monitors, where there is no screen, is refused.
- To send the mouse to a place, Windows wants a number from 0 to 65535 across all monitors together. Aim at the **middle** of the pixel, or big screens end up one pixel off.

## 2. Taking a picture

- Copy the screen through the normal Windows drawing functions, including see-through windows.
- Fill in solid colour where Windows leaves the "how solid" part empty.
- **Leaving Mikuda out:** **[changed, 2026-12-19]** Screen recorders must see Mikuda, so its windows are not excluded from captures. Each of Mikuda's own pictures paints flat grey over Mikuda's pixels (`src/system/covers.rs`), and comparisons skip them. The brain is told the grey patches are Mikuda.
- Protected video and some login screens come out black. Say so; do not guess.

## 3. Mouse and keyboard

- Send everything with the modern Windows input function, with our private mark on each event.
- Check how many events Windows accepted. If it took only some, release what was pressed and report the failure.
- **Typing any language:** send characters as Unicode, not as keys. An emoji is two halves; each half needs its press and its release. New lines and tabs go as real keys.
- **Special keys** such as arrows, Home, End, Delete and the right Ctrl and Alt need the "extended" flag, or the number pad answers.
- Know these names: letters, digits, signs, Ctrl, Alt, Shift, Win, Enter, Tab, Space, Esc, Backspace, Delete, Insert, Home, End, Page Up, Page Down, arrows, Caps Lock, Print Screen, F1 to F24. Accept common second names such as "return" and "control".
- Press a combination in the order given and let go backwards.
- Keep the list of what is held in one place, for [safety.md](safety.md) section 6.

## 4. Watching the user

- One watcher for the mouse and one for the keyboard, on a thread that does nothing else. Windows quietly removes a slow watcher.
- For each event: real or made by a program, the kind, and for a click whether it was on Mikuda's window.
- For keys keep only "Esc" or "other key". Skip the repeats of a held Esc.
- Starting must wait until the watchers really run, and say so if they do not.

## 5. Open windows

Finished code is in `moved/src/open_windows.rs`. What it does and why:

- Lists what has a button on the taskbar: visible, not hidden away on another virtual desktop, with a title, and a main window or marked as an app window. It leaves out Mikuda and the desktop itself.
- For each: title, program name, minimized or not, in front or not.
- It remembers what was in front before Mikuda, checked every 300 ms. The taskbar and Mikuda do not count. With no window in front, the Desktop is.
- The program name is the file name without its ending. Store apps all share one name, so use their title.

**Lesson, paid for: Windows can refuse a switch and still say it worked.** A background program may not push a window to the front. What works:

1. If it is minimized, restore it.
2. Hold Alt, made by us, just for the moment of the call.
3. Then **look at which window is really in front**, up to 20 times, 10 ms apart.
4. After about 50 ms try the second way Windows offers.
5. If it is still not in front, say it failed.

Never report success from what Windows returns. The same goes for opening things: File Explorer reports an error even when it opened the folder.

Closing only **asks** the app. It may ask about unsaved work, so "closed" is not certain.

## 6. Limits to tell the user

- A normal program cannot control a window that runs as administrator, or the screen Windows shows when it asks for permission. Say "That window runs as administrator, so I cannot use it."
- Nothing works on the lock screen.
- Some games ignore made-up input.

## 7. The pretend desktop and display

Tests must **never** touch the real mouse, keyboard, files or screen.

The pretend desktop:
- has one 1280 × 720 screen unless told otherwise, and can have several with different scaling and negative places
- shows a picture the test sets, and any front window
- writes down every action in order, instead of doing it
- can play real or made-up user input at any moment
- can be told to fail, hang, or be slow at the next capture, action or release
- can have named buttons at places, to test the name check **[new]**

The pretend display writes down what would be shown, and lets a test press Stop, Confirm, Cancel and Resume as a real hand, a program, or too late.

Use a clock the tests can move, so a 10 second wait takes no time.

## 8. How to test

- Everything above with the pretend desktop, on all three systems, on GitHub.
- Live tests that touch the real computer are marked and only run when asked for.
- By hand: two monitors with different scaling, if there are two. Click a corner of each.
- N2 is done when a small test command opens Notepad, clicks into it and types a line, and the user can stop it or take over at any moment.
