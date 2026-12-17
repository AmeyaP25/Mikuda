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

- It hears you with Whisper and speaks with Kokoro, both on this PC.
- "Hey Mikuda", or hold Ctrl+Space. Follow-ups need no name.
- It answers sentence by sentence, can be interrupted, and stops at "bye" or silence.
- English first. Bangla needs a bigger Whisper model to hear, and another voice to speak, as Kokoro has none. "Stop" works in Bangla already when typed.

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

A local model, Claude Code, Claude API, and later Codex and Gemini. You choose. Simple commands need no brain at all.

## 5. Ways of working

| Mode | What happens | When |
|---|---|---|
| Use my mouse | Mikuda moves the real pointer. Touch it and Mikuda pauses | First |
| Guide | It points and explains, you click | Phase 11 |
| Show only | It shows what it would do and changes nothing | Phase 11, and the last setup step |
| Background | Your pointer stays free. Works only in apps that allow it | Phase 11, the hardest |

The setup needs "show only" for its first try in phase 9, so build that small part then.

## 6. Later

- **Routines:** "Start my work setup" opens your apps and sites. Replays steps that worked.
- **Memory:** your folders, favourite apps and taste, in a file you can read and delete.
- **History** of what it did, with undo where possible.
- **Longer jobs** given to Claude Code or Codex after you say yes.
- **Private mode:** screen and voice never leave this PC.
- **Voice ID:** answers only to you.
- **App skills:** see the roadmap.

## 7. Safety in one line

Nothing is deleted for good or overwritten, risky things wait for a real click, and you can take over or stop at any moment. The full rules are in [safety.md](../safety.md).
