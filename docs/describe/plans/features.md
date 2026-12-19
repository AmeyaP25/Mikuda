# What Mikuda is and can do

Mikuda is a small character that floats on the desktop. You talk to it or type, it talks back if you want, and it does things on your computer where you can see it. The aim: everyday tasks faster than by hand.

Build order is in [roadmap.md](roadmap.md). Each feature is described in its own file one folder up.

## 1. The three things you see

| | What it is | When |
|---|---|---|
| Character | The cream head on its blue cloud, with a glass bar below | While Mikuda runs |
| Cursor | Mikuda's own hand | Only while it works |
| App window | Chat, tasks, history, settings | When you open it |

## 2. Talking

- It hears you with Whisper on this PC, or Sarvam in the cloud if you choose it. It speaks English with Kokoro on this PC, and Bangla with Sarvam.
- "Hey Mikuda", or hold Ctrl+Space. Follow-ups need no name.
- It answers sentence by sentence, can be interrupted, and stops at "bye" or silence.
- English and Bangla. Choose the speech model in Settings > Voice: English (on this PC), Bangla (on this PC, a Whisper trained on Bangla), many languages, or Sarvam in the cloud, or add your own. Bangla answers are spoken by Sarvam, as Kokoro has no Bangla. Instant commands are English only for now.

## 3. Doing

| Group | What |
|---|---|
| Screen | See, click, type, scroll, drag in any app |
| Apps and web | Open, switch, minimize, maximize, close, quit, websites, search |
| Files | Zip, unzip, rename, move, copy, open, show, Recycle Bin, undo |
| Pictures | Compress, convert, make a PDF |
| Time | Timers and reminders |
| Conversation | Chat, "bye", cancel, undo, ask again if unclear, say honestly what it cannot do |
| Settings by voice (phase 9) | Voice, speaking on or off, speed, volume, talk key, wake word |

## 4. Brains

A local model, Claude Code, Claude API, and later Codex and Gemini. You choose. Simple commands need no brain at all. The local engine and models are one click in Settings > Dependencies, on Windows and Mac.

## 5. Ways of working

| Mode | What happens | When |
|---|---|---|
| Use my mouse | Mikuda moves the real pointer. Touch it and Mikuda pauses | First |
| Guide | It points at each step and says what to do; you do it with your own hands, and it waits | Built in phase 11a |
| Show only | It points at what it would do, step by step, and changes nothing | Built in phase 11a; a small part in phase 9 for the last setup step |
| Background | It works on web pages in its own Chrome window. Your mouse and keyboard stay free | Built in phase 11e, for Chrome on Windows |

**How Show only and Guide work (11a).** The brain gets the screen and its tools as usual, but every action is pointed at instead of done: Mikuda's own cursor waits beside the thing with a blue outline, amber when the step is risky, and the bar says the step ("I would click \"Compose\"" or "Your turn: Click \"Compose\""). Nothing is ever sent to the computer.

- **Show only** points at each step for 1.5 s. Steps on a screen that is not there yet are only named.
- **Guide** waits until you have done each step: a click inside the outline, or typing, keys or scrolling followed by a short rest, or another window in front. Then the brain sees the new screen and gives the next step. A click somewhere else pauses it. After 2 minutes with nothing done it stops. Stop and Esc twice end it as always.
- Instant commands that would act go to the brain instead, so it can show or guide them. With no brain they say they did nothing.
- Without the ability to see the screen, Show only falls back to steps in words, as in phase 9.

**How Background works (11e).** Press Background, then ask: "find three hotels in Rome for May". Mikuda works in its own Chrome window behind yours while you play or write. It uses a small add-on in your own Chrome, so there is no new sign-in.

- The bar always says the site, the step and Stop. Before a risky click it says "I need your OK" and waits 30 s for your click.
- Bring its window to the front and it pauses: the page is yours. Then click another window and say "go on".
- "In the background, …" in front of a request does only that one task there.
- It never fills in passwords, codes or cards, never uses your clipboard, and never downloads or uploads files.
- It never changes to your real mouse by itself.
- **Not built:** desktop apps, and Edge. Each needs its own tests and its own safety text first. More in [background.md](../background.md).

## 6. Later

- **Routines:** "Start my work setup" opens your apps and sites. Replays steps that worked.
- **Memory:** your folders, favourite apps and taste, in a file you can read and delete.
- **History** of what it did, with undo where possible.
- **Longer jobs** given to Claude Code or Codex after you say yes. Built in phase 11c, for files in one folder: sort it, write a report from it, change text files. Say "as a job: …", or the brain offers one. It cannot run programs, so it can edit code but not test it.
- **Private mode:** screen and voice never leave this PC.
- **Voice ID:** answers only to your voice. Built in phase 11d: you read 6 sentences once, and from then on spoken requests in other voices are refused. Anyone can still say "stop", and the talk key works for whoever holds it. A filter, not a lock: Confirm stays a real click.
- **App skills:** see the roadmap.

## 7. Safety in one line

Nothing is deleted for good or overwritten, risky things wait for a real click, and you can take over or stop at any moment. The full rules are in [safety.md](../safety.md).
