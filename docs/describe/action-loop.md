# The action loop and moving the pointer

How a request becomes clicks. Read [safety.md](safety.md) first. Phases N2 (doing) and N4 (with a brain).

## 1. The loop

1. A request comes in: typed on the bar, typed in the app, or spoken.
2. Wait until the user's hands are off, see section 5.
3. If it is an instant command, do it with no model ([instant-and-direct.md](instant-and-direct.md)).
4. Otherwise take a screenshot and send it with the request to the brain.
5. The brain answers with words, actions, or both. Words are shown and spoken as they arrive.
6. Each action goes through the safety check, then is done.
7. Take a new screenshot and send the result back to the brain.
8. Repeat until the brain sends no more actions. Show "Done".

**Streaming (wanted in N4):** do each action as soon as it has fully arrived, without waiting for the whole reply. Every action still passes the safety check. One bad action stops everything after it, and the brain is told which ones were done.

## 2. What can be asked for

| Action | Details |
|---|---|
| Look | Take a screenshot and change nothing |
| Move, click | Left, right or middle. One or more clicks. Must say what it clicks |
| Drag | From one point to another |
| Scroll | At a point, in steps. Up is positive |
| Keys | One combination, such as Ctrl+L |
| Type | Any text, any language |
| Wait | A number of milliseconds |
| Draw | Circle, box, arrow or words on the screen, to show the user something. Clear them |
| Open a website or app | By address or name |
| Windows | Switch to, show, minimize, maximize, close |
| Paste | Put text on the clipboard and paste it, for long text |
| A planned file action | Only one Mikuda planned itself |

- Points are parts of the picture from 0 to 1, from the top left. Not pixels: models get smaller pictures than the real screen.
- A point belongs to the picture it was seen on, and to the screen that picture shows.
- Check every value before doing anything: inside 0 to 1, a size above zero, no empty key or name. Say in one sentence what was wrong, so the model can fix it.
- The answer to the brain says: done, refused and why, or done but not seen. It also says how long it took.

## 3. Moving like a person

- The pointer glides and does not jump: planned for **180 ms**, measured at about 0.23 s. Slower feels slow. Faster is hard to follow.
- **[new, 2026-12-19, asked for by the user]** A step of a list that the next step follows at once (no `expect`, no window to wait for) is brisk: a glide of **70 ms**, drag moves 8 ms apart, and a pause of 40 ms after it instead of waiting for a still screen. Every check is the same.
- The path bends slightly, about 8% of the distance, and slows down on arrival.
- Send a new position about every 8 ms. Work out each position from the **clock**, not by counting steps, or a busy computer makes the glide slow.
- If the bend would leave the screens, skip those points. Always end exactly on the target.
- A drag presses, moves in about 12 small steps, then lets go. Some apps ignore a drag that jumps.
- Text is typed one character at a time, so it can be stopped in the middle of a word.
- **Check for stop between every step**, of a glide, drag or text.

## 4. Pictures for the brain

- The brain gets a picture made smaller, as JPEG. The right size differs for each brain ([brains.md](brains.md)).
- Take the picture after hiding or leaving out Mikuda's own windows.
- Remember which picture had which size, position and monitor, so a point can be turned back into a place on the screen.
- Wait a moment after an action before the new picture, or it shows the old screen. The old version did not wait for apps to finish drawing. **[new]** Take two small pictures 50 ms apart and go on when they match, with a limit of about 500 ms.

## 5. Waiting for hands off

**Lesson:** pressing Enter to send a request also lets go of Enter a moment later, and the hand often still moves the mouse. The old version first waited a fixed 2.5 s, which felt slow.

- Wait until there was no real input for **300 ms** and no key or button is down.
- Never wait more than **2.5 s**.
- Moves of 6 pixels or less do not count.
- A spoken request needs no wait for a key, but the same check runs.

## 6. What can go wrong

| Problem | What to do |
|---|---|
| The app changed while the model was thinking | Refuse, take a new picture, tell the model |
| A click went to Mikuda itself | Mikuda's windows let Mikuda's own clicks through ([character-and-bar.md](character-and-bar.md)) |
| The model answers with broken actions | Tell it what was wrong. After 3 bad ones in a row, stop with an error |
| The picture after an action fails | Say "done, but not seen". Do not repeat the action |
| The user takes over in the middle | Keep only whole steps in the conversation. An action with no result would confuse the model later |

## 7. How to test

- With the pretend desktop: each action arrives once, in order, at the right place, on one and two monitors, with a smaller picture.
- A glide ends on the exact pixel and takes 150 to 300 ms by the clock.
- Stop in the middle of a glide, a drag and a long text.
- A reply with a good, a bad and another good action does only the first.
- By hand: type a line with English, বাংলা and an emoji in Notepad, then draw a line in Paint.
