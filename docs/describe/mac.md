# Mac

Phase N8. The old version was never tried on a Mac by us, so treat all of this as "should work".

## 1. Permissions

macOS asks for each, and each has its own page in System Settings:

| Permission | Without it |
|---|---|
| Screen Recording | No pictures |
| Accessibility | No clicks or keys |
| Input Monitoring | Cannot see the user take over, so **Mikuda must not act** |
| Microphone | Cannot hear |

- Check without causing a question. Ask only when the user presses a button in setup.
- macOS treats a changed, unsigned program as a new one, so the user may have to give permission again after every update. Signing needs a paid Apple developer account.

## 2. Screen

- macOS counts in **points**, pictures are in **pixels**. A Retina screen has 2 pixels a point. Inside Mikuda use pixels, and turn them into points at the last moment.
- With a Retina and a normal screen side by side, do not multiply every place by one scaling: the screens would overlap. Lay them edge to edge, in both directions, also left of and above the main one.
- Skip mirrored screens.
- A picture can leave out single windows, so Mikuda can stay visible. Use Apple's newer ScreenCaptureKit; the older functions are being retired.

## 3. Mouse and keyboard

- Put our own private number on each event, to tell it from the user's.
- Moving with a button held must be sent as a **drag** event, or apps ignore it.
- A double click needs its click count on each event.
- The key that says "delete" on a Mac is Backspace. There is also a forward delete. Both must ask first.
- Shortcuts use Command, not Ctrl.
- Type text as Unicode, one character at a time.

## 4. Watching the user

A listener that only reads. macOS **switches it off** if it is too slow. Treat that as "I cannot see the user's hands" and stop.

## 5. Windows on screen

- All window work must be on the program's **first** thread. Start the rest on another one.
- A floating panel that does not take focus, shows on every desktop and over full-screen apps, with no icon in the Dock.
- Such a panel cannot normally take typing. Allow it only for the text box.
- Window places count from the **bottom** left here, and from the top left elsewhere.
- If the monitors change, draw everything again.

## 6. Needs its own Mac version

Open windows, selected files, Trash, undo, clock times for reminders, talk key, app list, voice library and one-at-a-time.

## 7. How to test

GitHub can only show that it builds. Someone with a Mac must try: permissions from zero, two screens, takeover by key and mouse, Esc twice, Confirm, typing, voice.
