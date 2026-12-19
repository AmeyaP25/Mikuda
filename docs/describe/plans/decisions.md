# Decisions, and why

## 1. The user

- Writes simple English. Answer in plain, short English.
- Wants to hear what you understood **before** you code something big.
- Plans first. Writing a plan is not permission to build.
- Wants Mikuda to be fully their own, for Windows, Mac and Linux.
- Wants talking to feel natural, and cares more about speed than about a small gain in hearing.

## 2. Decided by the user

| Decision | Date |
|---|---|
| The name is Mikuda, for the app and the character | 2026-12-16 |
| Brains: local, Claude, Codex, Gemini. llama.cpp, **not Ollama** | 2026-12-16 |
| Windows look like the user's own app Homeport | 2026-12-16 |
| Everything is written again as own code. Windows, then Mac, then Linux | 2026-12-17 |
| The character and blue cloud stay as they are | 2026-12-17 |
| The cloud does not move with the head. It turns slowly, only while thinking or working | 2026-12-17 |
| No icon follows the user's pointer. It was choppy | 2026-12-17 |
| Cursor, quick panel and setup are our own new drawings | 2026-12-17 |
| Mikuda should know what is open without asking a model | 2026-12-17 |
| The assistant may commit to the new repository, and asks before the first push | 2026-12-17 |
| The repository is public now (it was private before); the website says so and links to it | 2026-12-19 |
| Live tests come together, after all the N phases are built, not after each one | 2026-12-18 |
| Mikuda's own license is MIT | 2026-12-18 |
| The bar sits in the middle under the character; every bar with Stop has the same width | 2026-12-18 |
| A real click stays the only yes. Confirming by voice was asked for and refused | 2026-12-18 |
| Voice ID is a filter, not a lock. Anyone may say "stop". The talk key skips the check. "Forget everything" keeps the voice. Windows only for now | 2026-12-19 |
| Background works through an add-on in the user's own Chrome, not a browser of Mikuda's own: a new sign-in would look like stealing a password | 2026-12-19 |
| Background is off until chosen, stays on until another way is chosen, and is for Mikuda's own Chrome window only | 2026-12-19 |
| Mikuda stays small; everything big is one click in a Dependencies tab. Windows and Mac are described together | 2026-12-19 |
| People may connect any AI, also their own server. Mikuda's own local way stays llama.cpp | 2026-12-19 |

## 3. Chosen while building, not disputed

- Rust, with no Python or Node.js needed to run it.
- "Hey Mikuda" or the talk key, not any talking. English first.
- Risky actions by a real click only, never by voice.
- Windows are drawn with web pages inside a native window (WebView2). Character and cursor are drawn by our own code.
- The screen is looked at only during a task. The microphone listens on this PC for the name.
- Speech stays on the small English model: 0.4 s against 1.3 s.

## 4. Tried, and what we learned

| What happened | What we do now |
|---|---|
| Windows refused to switch windows but said it worked | Look at which window is really in front |
| Opening a folder worked, but Windows reported an error | Do not trust that answer for File Explorer |
| A fixed wait of 2.5 s before each command felt slow | Wait for 0.3 s of quiet hands |
| Names were misheard and words cut off | Tell Whisper the app names. Wait 0.8 s of silence |
| Whisper wrote "Thanks for watching" for silence | Drop known made-up sentences |
| Claude stopped without a word when the mouse was touched | Say it aloud. Let an answer that needs no screen go on |
| The voice skipped words it did not know | Change words into ones it knows |
| A timer message was joined to the next reply | Keep them apart |
| Codex did not see pictures | Send no structured data together with a picture |
| Clicking in a covered window took the front; so did the add-on in Edge | Background works in Chrome only, through the add-on |
| The pretend page was too kind: a real page and a real Chrome showed three more faults in Background | Try each new part once with the real program, in a browser profile made for the test |

Never tried for real in the old version: a whole spoken conversation, and most actions by voice. Do not assume they work.

## 5. Open questions

| Question | Until answered | Needed by |
|---|---|---|
| Shape and colour of our cursor | Blue, own shape. Show pictures first | N3 |
| Open source or closed? | No license chosen | N7 |
| A Mac and a Linux computer to test on? | Marked "not tested" | N8, N9 |
| Phases 7 to 11 after Windows, or after Mac and Linux too? | After Windows | N7 |
| Bangla too? | English first | Built on 2026-12-19: Bangla hearing and spoken Bangla answers (Sarvam) |
| When do app skills come? | **Decided by the user on 2026-12-19:** now, as phase 12. What is left of phase 7 is mostly measuring, done in the testing round | 12 |

## 6. This PC

Windows 11, RTX 4070 with 12 GB, 32 GB of memory. Local model in `C:\AI Models\Qwen4-35B-A3B`. Python and the GitHub command line tool are not installed.
