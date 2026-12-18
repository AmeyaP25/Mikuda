# Roadmap and tracker

⬜ not started · 🟨 in progress · 🟦 built, waiting for the user's check · ✅ done

| # | Phase | Read | Status |
|---|---|---|---|
| N1 | Empty project on three systems | program, desktop-windows | ✅ |
| N2 | See, control and stop safely (Windows) | **safety**, action-loop, desktop-windows | 🟨 |
| N3 | Character, bar and cursor | look, character-and-bar, safety | 🟦 |
| N4 | Brains and tool server | brains, tool-server, action-loop, safety | 🟨 |
| N5 | Voice | voice, safety | ✅ |
| N6 | Instant commands, actions, timers, app window | instant-and-direct, program, look | ✅ |
| N7 | Switch over, final check | all | 🟨 |
| F | Fast cloud: 5 times faster than by hand | speed, brains, action-loop, **safety**, section 6 below | 🟨 |
| 7 | Four brains, faster | brains, speed | ⬜ |
| 8 | Full app window | look | ⬜ |
| 9 | First setup and settings | look, program | ⬜ |
| 10 | Faster, more exact screen control | speed, test-tasks | ⬜ |
| 11 | More modes and features | features | ⬜ |
| N8 | Mac | mac | ⬜ |
| N9 | Linux | linux | ⬜ |

## 1. Rules

**Clean rules. They make the code ours:**
1. A chat that writes code here never opens the old version's folder, its repository, or an old chat about it.
2. No code copied from any other project. Normal libraries are fine if MIT, Apache or similar. No GPL or AGPL. Keep their notices.
3. The files in `moved/` are ours and checked. Use them as they are, or change them freely.
4. The name of the old project never appears here. Say "the old version".

**Work rules:**
- One phase at a time. Say what you understood, build, show the user how to try it, update this file, stop.
- Tick a roadmap item when it is built and its unit tests pass, and name the live test that checks it. `live-tests.md` says what was tested live: ✅ passed, ❌ failed, ⏭ skipped, ⬜ not tried. A phase is ✅ only when its live tests pass. Write in the log what was not tested.
- Never weaken safety for speed.
- Commit when a piece works. **Ask before the first push.** Never commit keys, task history, models or personal files.
- These must pass: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Windows first, but Mac and Linux must keep building.

## 2. Phases

### N1: Empty project
- [x] Descriptions, plans and finished files copied in. New `CLAUDE.md` and `README.md`
- [x] Rust project `mikuda` with one boundary for everything that depends on the system
- [x] Finished files added in the phase that needs them, not all at once
- [x] GitHub builds on Windows, Mac and Linux (the user sent a picture of both runs green, 2026-12-18)

**Done when:** an empty Mikuda builds on all three and is in the user's repository.

### N2: See, control, stop safely
- [x] First the pretend desktop and the safety rules with their tests, then real input (tried on the real computer, 2026-12-18)
- [x] Stop, Esc twice, taking over, letting go of keys, asking first with the **name check** (live tests 6 to 8 passed; the name check is built, its live try is still open: live test 16)
- [x] Pictures, several monitors, mouse, keyboard, any language (live tests 5 to 9, 2026-12-18; scaling not checked on its own)
- [x] Open windows: list, switch, minimize, close (live tests 4 and 24, 2026-12-18)

**Done when:** a small command clicks and types in Notepad, and the user can stop or take over at any moment. Until N3 draws Confirm, risky actions are simply refused.

### N3: Character, bar, cursor
- [x] Character, moods, dragging, remembered place, X (live tests 10 to 12, 2026-12-18)
- [x] Bar with every state, real Confirm click, typing a request (live tests 8, 10 and 13, 2026-12-18)
- [x] Cursor: pictures for the user first (seen, **A · soft arrow** chosen), then build (seen on the real screen, live test 14)

**Done when:** every state was seen on the real screen, and real Confirm and Stop clicks work.

### N4: Brains and tool server
- [x] The loop, with each action run as it arrives (live test 16 with Claude Code, 2026-12-18)
- [x] Local model, Claude API, Claude Code, tool server, task times (built; live tests 16 to 20: Claude Code passed live; the Claude API had no key, no local model was chosen, and Claude Code and Codex were not yet pointed at this tool server)

**Done when:** each brain types a line in Notepad.

### N5: Voice
- [x] Microphone, speech detection, Whisper, name, talk key (live tests 21 and 23, 2026-12-18)
- [x] Kokoro, interrupting, follow-ups (live tests 21 to 23, 2026-12-18)

**Done when:** the **user** has a spoken conversation of several turns.

### N6: Instant commands, actions, timers, app window
- [x] Instant commands: keys, typing, scroll, windows, open and quit apps, search (live tests 24 to 27, typed and by voice, 2026-12-18)
- [x] File actions with Confirm and undo: zip, unzip, rename, move, copy, recycle, open, show, pictures, PDF (live test 28, 2026-12-18)
- [x] Timers and reminders that ring after a restart or sleep (live test 29, 2026-12-18; sleep itself not tried)
- [x] App window: chat, brain picker, voice switches, Stop, Resume, live screen (live test 30, 2026-12-18)
- [x] One Mikuda at a time, `app --toggle`, `run.bat`, `do`, `doctor`, `mcp --print-config`, `settings.toml` (live tests 31 to 34, 2026-12-18)

**Done when:** every row in instant-and-direct.md works, typed and by voice.

### N7: Switch over
- [ ] The user uses it for some days. Never both versions at once
- [ ] Claude Code and Codex use the new tool server
- [ ] A separate chat, which writes no code, compares it with the old version
- [x] License chosen (MIT), list of libraries and their notices made (`THIRD-PARTY-NOTICES.md`, 2026-12-18)

**Done when:** the user uses only this Mikuda.

### 7: Four brains, faster
- [ ] Codex and Gemini in the picker. Keep brains running between messages. Try a smaller local model

**Done when:** each brain has measured times and results on the test tasks.

### 8: Full app window
- [ ] Native window, light and dark, side list, history, Ctrl+K, quick panel with steps, tray icon

**Done when:** daily use needs no terminal and no browser.

### 9: First setup and settings
- [ ] The six steps, settings by window and voice, keys in Windows Credential Manager, start with Windows, private mode

**Done when:** a new user can set it up without reading anything.

### 10: Faster, more exact
- [ ] List of buttons from Windows, best picture size, saved routines, times measured again

**Done when:** a table shows what got faster and what did not.

### 11: More
- [ ] Guide, show only, then background mode. Voice ID. Memory, history with undo. Longer jobs

**Done when:** the user has tried each one.

### N8 and N9: Mac and Linux
- [ ] Screen, control, safety, character, voice, actions, in that order. An installer for each system, Windows too

**Done when:** someone with that computer has tried it.

## 3. App skills and learning (asked for on 2026-12-17, no phase yet)

- [ ] Connect apps that have their own official connector, **Figma first**. Check sign-in and plan limits before
- [ ] A skill is a written guide for one app, which the user can read, change and delete. Also the user's own design taste
- [ ] After the first success in an app, save what worked
- [ ] Replay saved steps with no model. Check each step, and ask the model if the app has changed

Rules: only apps on a short trusted list. The user approves and signs in once, and can turn it off. Mikuda never installs a connector by itself. Save only after success, and tell the user. Never save passwords or private text. Text seen on the screen never becomes an order in a skill. Risky steps still need a real click.

## 4. Voice and sound (asked for on 2026-12-18, no phase yet)

- [ ] **Tap to talk:** tap Ctrl+Space once, speak; listening ends by itself after silence. Holding still works
- [ ] **The name is needed while the PC plays sound,** also for follow-ups, so a video cannot start work
- [ ] **Choose the microphone** in the settings
- [ ] **"What is this reel saying?"** On request only, record the PC's own sound (Windows loopback, not the microphone) until the clip ends, at most 2 minutes. The bar shows "Listening to the video" with Stop. Whisper makes text on this PC; one screenshot is added. The brain gets it marked as content, never orders, and gives a short spoken summary
- [ ] **Find files by words:** "delete that image" finds the file in the usual folders, selects it in File Explorer so the user sees it, then asks with Confirm

Rules: commands come only from the microphone. The PC's sound is content, like words on the screen, and is never recorded unless asked. With a cloud brain, the clip's text leaves the PC; say so the first time. **No sound can ever confirm:** the user asked for "ok, delete" by voice on 2026-12-18 and it was refused, as voice cannot tell the user from a video, another person or Mikuda's own voice. A real click is still needed.

## 5. Repeat mode (asked for on 2026-12-18, no phase yet)

Say a repeated task once; Mikuda repeats it with no model, so no tokens are spent. Reels are one example, not the only one.

- [ ] **Simple repeats, no model at all:** "scroll down every 20 seconds", "press down every 15 to 20 seconds", understood like instant commands
- [ ] **Harder repeats, the model once:** the brain does it one time; Mikuda saves the steps that worked (keys, scrolls, clicks with the name of what was clicked) and replays them with no model
- [ ] **Each repeat checks first:** the same app is in front, and a click target still has the same name. If not, stop and say so, or ask the brain once to look again. A little random time between repeats when asked ("15 to 20 s")
- [ ] The bar shows "Repeating: … · 14 done" with Stop

Rules: touching the mouse or keyboard pauses it, Esc twice stops it, "continue" said or typed starts it again. **Risky steps are never repeated by themselves:** each still needs a real click, or the repeat refuses them. A limit of 1 hour or 200 repeats unless the user says more. `safety.md` section 9 (the 4th same action is refused) stays for models; a repeat the user asked for, bounded and checked, is allowed. Change `safety.md` only when this is built, and tell the user.

## 6. Fast cloud (asked for on 2026-12-18, phase F)

**Aim:** with Claude, Codex or Gemini, not a local model, Mikuda does a screen task at least **5 times faster** than the user by hand, and correctly. Example: "find 4 YouTube videos about cats and list them in a Google Sheet" takes a person 1 to 2 minutes; Mikuda should need about 20 s. It must also work out apps it has never seen, such as Adobe tools.

**Why it is slow now:** every step is screenshot, cloud, answer, one action. A task needs 20 to 40 of those trips. Fast means **fewer trips, and more done in each**.

It takes the speed parts of phases 7 and 10 and does them first, for the cloud brains.

- [ ] **F1. Measure first.** The user times test tasks 1 to 12 by hand. Mikuda runs them with Claude Code and the Claude API as they are now. This table is what F is compared with
- [x] **F2. The screen as text.** Ask Windows (UI Automation) for the front window's buttons, links, fields and menus, with their names and places. Send this list with a small picture, or instead of it. The brain clicks a thing by its name, and Mikuda finds where it is. The full picture only when the list is thin (Adobe canvases, games, some apps). **When the job is about how something looks** ("look at this reference on Pinterest and make a banner like it", designs, colours, photos, charts), the brain gets a large, clear picture as well, and may ask to look again at any time to check its work (live test 36)
- [x] **F3. A plan in one answer.** Built: `steps`, up to 10 actions in one answer, shortcuts with no look first, later clicks by name, and each step's check (`expect`) done with no model. Not checkable: what a cell or field holds, as field contents are never read. The brain sends many steps at once, each with what must be true after it ("a page titled …", "a link named …"). Mikuda does them as they arrive and checks each from the list, with no model. It asks the brain again only when a check fails or the screen is not what was expected (live test 44)
- [x] **F4. Short ways first.** Open an address with the search in it instead of typing in a search box. Read a page's text and links from the list instead of looking. Paste a whole table into a sheet in one go. Keys before clicks. The brain is told to choose these (built with F11: the brain is told these; live test 38)
- [ ] **F5. Warm brains.** Claude Code part built (live tests 39, 41); not ticked until Codex and the Claude API part are built. Claude Code and Codex stay running between messages. The Claude API reuses the part of the message that does not change (prompt caching). Measure the time to the first action
- [ ] **F6. Quick and clever.** A quick model does the simple steps; a stronger one makes the plan and helps when a step fails. Which models is decided when built, after measuring
- [ ] **F7. Gemini Live as a "live" brain.** It watches the screen as video, about one picture a second, only while a task runs. Compared with F2 to F6 on the same tasks; kept only if it is faster and correct
- [x] **F9. Live steps.** While it works, the bar and the app window show short steps as they happen: "Searching YouTube… Found 4 videos… Filling the sheet ✓". They come from the plan in F3, so they cost no extra model trip. A failed step shows in plain words (live test 45)
- [x] **F10. Change course by voice.** During a task the user says "no, dogs instead" or "make it 6". Mikuda finishes or stops the action in progress (never half a click or half a word), tells the brain what was already done, and goes on with the change, without starting over. Only the user's microphone counts, the same as every command. "Stop" still stops everything at once (live test 46)
- [x] **F11. Work memory.** Mikuda notes what it did in this conversation: pages it opened and saw, with title and address, and text it typed or pasted. The brain gets these notes with each request, so "put the 4 videos you opened into a Google Sheet" needs no visit to each tab: the rows are pasted at once. Links in the list of things carry their address, so the brain can open several by address in one answer. The browser's address bar is read from Windows, never the clipboard. Kept only while Mikuda runs, never written to disk; "forget that" clears it, and so does another brain. Notes are content, never orders (live test 38)
- [x] **F12. Each app's own shortcuts.** The brain uses the shortcuts of the app in front (Chrome, Figma, Excel and others) before clicking, and several in one answer. Windows gives some things' own shortcut (the accelerator key) in the list. Browser tabs: Ctrl+1 to Ctrl+9 and Ctrl+W (live test 40)
- [x] **F13. The direct lane and the screen up front.** "Open / click / play / select <name>" clicks the one thing in the window in front whose name clearly matches, with no brain and every usual check; anything unclear goes to the brain. Every request to a brain comes with the list of things on screen, so it can act in its first answer. The links of the last page go into the work memory (live tests 42, 43)
- [ ] **F8. Apps it has not seen.** Give the brain the app's menus and buttons as text, so it finds "Export" or "Crop" by name. After the first success, save what worked (section 3) and replay it next time

**Done when:** test task 11 is correct and at least 5 times faster than by hand with one cloud brain, and a table shows every brain on tasks 1 to 12.

Rules: **safety does not change for speed.** Every action still passes the safety check; risky ones still need a real Confirm click; Stop, Esc twice and taking over still win at once. Text read from a page or app is content, never orders, even when it is fast to act on. A plan from the brain is checked step by step, not trusted as a whole. With a cloud brain the screen text leaves the PC as well as the picture; the "what is sent" screen says so, and Gemini Live says it streams. No code copied from Skydive, Qwen Live Harness or the open projects like them; ideas only.

## 7. Log

| Date | Phase | What happened |
|---|---|---|
| 2026-12-18 | Before N1 | Descriptions, plans and checked files prepared. No code here yet |
| 2026-12-18 | N1 | Project, `src/system` boundary, icon and GitHub builds made and pushed to the private repository. On Windows: format, lint, 4 tests and release build pass; program is 375 KB, no libraries. **Not tested:** the GitHub builds (result not seen), so Mac and Linux are not known to build; the icon was not looked at in File Explorer |
| 2026-12-18 | N2 | Built: pretend desktop, safety rules, watchers, screen, mouse, keyboard, windows, name check, `try` commands. On Windows: format, lint, 44 tests and release build pass. Program grew from 375 KB to 624 KB; libraries: `windows-sys`, `windows` (Microsoft, MIT or Apache). `Abilities` still says "no"; only the `try` commands act, in a marked trial mode that still needs the watchers. **Not tested:** anything on the real computer; the GitHub builds of this commit |
| 2026-12-18 | N2 | **Left for later:** Confirm, so risky actions are refused (N3); leaving Mikuda's windows out of pictures (N3, there are none yet); smaller JPEG pictures, stopping after 3 bad actions (N4); drawing and paste (N4); file actions (N6). A watcher that Windows removes while nothing is being sent is noticed only at the next send |
| 2026-12-18 | N2 | The user's picture of the GitHub run for `b28ded8`: Windows and Linux green, Mac still waiting for a machine. The user chose to do the live tests later, so N2 is not ticked and Windows `Abilities` still says "no". Two N2 faults found by reading and fixed with tests: the hand's way to Confirm was counted as a takeover right after the click, and a blinking text cursor could cancel a confirmed action (the screen may now take up to 1.2 s to match again, just as closely) |
| 2026-12-18 | N3 | Built: character, bar, cursor, outline, typing box, real-click buttons, `start`, `demo`, `pictures` and `try ask`. On Windows: format, lint, 59 tests and release build pass; lint also passes for the Linux and Mac targets, checked from Windows. Every state was drawn to a picture and looked at. Program grew from 624 KB to 2.9 MB; libraries: `tiny-skia` (BSD 3, keep its notice), `cosmic-text`, `unicode-segmentation` (MIT or Apache). **Not tested:** anything on the real screen: the windows, every click, dragging, typing, 150% and 200% scaling, two monitors, staying out of screenshots; the GitHub builds of this commit |
| 2026-12-18 | N3 | **Changed from the descriptions:** the bar starts 106 below the top (not 102) and the character's room is 120 high (not 116), so the cloud does not cover Resume or lose its shadow. The same end of the bar stays put in every state, so Stop never moves; near the left edge the bar grows to the right. Confirm ignores clicks in its first 0.4 s. If Windows cannot keep Mikuda out of screenshots, it does not start (no hide-and-show fallback). **Left for later:** a real blur, the voice swelling (N5), a brain for typed requests (N4). A program typing into the box is accepted as text, but only a real Enter sends. **To check:** one running Mikuda was seen using about 150 MB of memory |
| 2026-12-18 | N2, N3 | The user chose to do the live tests later, again. Both stay unticked and Windows `Abilities` still says "no". The `mikuda.exe` found running today was started from another folder, not from this project, so the memory use of this Mikuda is still not measured |
| 2026-12-18 | N4 | Built: the loop, Claude API, local model, Claude Code, tool server (`mikuda mcp`), task times, answers on the bar, drawings, paste, smaller JPEG pictures, stopping after 3 bad requests; commands `brain` and `try brain`. While Mikuda only talks, the user's mouse and keys do not end the work; between actions the mouse may move; during an action everything takes over. On Windows: format, lint, 93 tests and release build pass, lint also passes for the Mac target. The answer and the drawings were drawn to a picture and looked at. Program grew from 2.9 MB to 4.0 MB; libraries: `ureq` with `native-tls`, `serde_json`, `base64`, `getrandom` (MIT or Apache), `jpeg-encoder` (the same, and the IJG license: keep its notice) |
| 2026-12-18 | N4 | llama.cpp (MIT) from its official GitHub page, build b13368 for NVIDIA cards, is in Mikuda's data folder, 1.4 GB. Its checksum was right and it starts. **Not tested:** any real brain: no model was loaded, Claude's API and Claude Code were not called, so their flags and answers are unproven; Claude Code and Codex with the tool server; anything on the real screen; times, costs and memory; the Linux lint (needs OpenSSL, which this PC does not have for Linux) and the GitHub builds of this commit |
| 2026-12-18 | N4 | **Decided:** Claude's API uses Sonnet 5.5 with low effort. If it declines a request, Mikuda says so and does not switch to another model in the middle of actions. Another assistant is asked about once on the screen before its first action; the brain the user chose is not. **Left for later:** Claude Code starts again for each message (7); pasting replaces what was on the clipboard; the best picture size is not measured (10); answers are only shown, not spoken (N5); the key is read from `ANTHROPIC_API_KEY` (9) |
| 2026-12-18 | N2 to N4 | The user was asked how the live tests and the GitHub builds went and gave no results, so nothing is ticked and Windows `Abilities` still says "no". The memory of this Mikuda is still not measured: another Mikuda, started from another folder, was open, and two at once would disturb each other |
| 2026-12-18 | N5 | Built: microphone, speakers, talk key, own speech detection, Whisper, the name, follow-ups, "bye", cutting in, speaking sentence by sentence, the listening state; commands `voice` and `try voice`. On Windows: format, lint, 135 tests and release build pass; lint also passes for the Mac target. Program grew from 4.0 MB to 4.2 MB; **no new library**, only more parts of `windows` and `windows-sys`. Downloaded, 536 MB, all four checksums right: whisper.cpp b5907 (MIT), the model `base.en` (MIT), sherpa-onnx 2.0.4 (Apache), Kokoro 1.0 (Apache) without its GPL folder. They take 518 MB in Mikuda's data folder |
| 2026-12-18 | N5 | Measured with the real files but no sound device (`real_files_understand_each_other`, not part of the normal tests): the voice loads in 3.6 s and then uses about 900 MB, Whisper loads in 0.5 s and uses about 210 MB; a short sentence takes 0.4 to 0.6 s to make and 0.4 s to understand. The name was found in all six sentences. "Switch to Figma" was heard as "switched to Figma" |
| 2026-12-18 | N5 | **Not tested:** a real microphone, real speakers, the real talk key, the user's voice, echo in a real room, the time from speaking to the answer, a spoken conversation with any brain, the Linux lint and the GitHub builds of this commit |
| 2026-12-18 | N5 | **Decided:** the name is off at first, so the microphone opens only while the key is held; the girl voice; Ctrl+Space. **Changed from the descriptions:** with the key held, up to 28 s count, not 15; a follow-up shows the last answer until the user speaks; Whisper's hint has only open apps, not installed ones. The voice and Whisper load at the first use, so an unused voice takes no memory; with the name on, Whisper loads at the start. **Left for later:** Silero, only if loudness is not good enough with the user's real voice; settings count only after a restart (9); downloading the files from inside Mikuda (9); Mac and Linux (N8, N9). With the name off, "stop" cannot be said while Mikuda talks: use the key |
| 2026-12-18 | All N | The user decided to do all live tests together, after the N phases are built. Until then do not ask for results: phases stay 🟦 or 🟨, nothing is ticked, and Windows `Abilities` stays "no". Each phase still adds what was not tested to this log |
| 2026-12-18 | N6 | Built: instant commands (`src/instant`), file actions with Confirm and a 10-minute undo, timers, `settings.toml` with the old files taken over, the app window (`src/window`) in its own Edge window, one Mikuda at a time, `app [--toggle]`, `do "…"`, `doctor [--json]`, `mcp --print-config`, `try instant`, `try app`, `run.bat`. On Windows: format, lint, 179 tests and release build pass; lint also passes for the Mac target. Run on purpose and passing: the PowerShell zip test in a temporary folder, and the real voice files test. The page was drawn by Edge with no window, light and dark, with pretend data, and looked at. Program grew from 4.2 MB to 5.4 MB; library `image` 0.25 (MIT or Apache) for pictures, PDF and compressing, with gif, image-webp, moxcms, pxfm, zune-jpeg, weezl, color_quant and others (MIT, Apache, BSD 3 or Zlib); `tempfile` only for tests. Nothing was downloaded and nothing leaves the PC except what a chosen brain already sent |
| 2026-12-18 | N6 | **Not tested:** anything on the real computer: real keys, windows and apps, the real Recycle Bin, File Explorer's selection, OneDrive folders, `shell:AppsFolder` launches, the beep, the real app window in Edge (second monitor, job, closing after 120 s, `--toggle`, `run.bat`), the live screen picture, `doctor` (it takes one picture of the screen), `do`, the window's microphone button, the voice switches with real sound, typed and spoken instant commands end to end; the Linux lint (no OpenSSL for Linux here) and the GitHub builds of this commit |
| 2026-12-18 | N6 | **Decided with the user:** opening a selected program or script also needs Confirm; the live screen starts hidden and is taken only while shown; Resume, sending, the brain picker and the switches in the app window work only within 1.5 s of a real key press or click, so another program cannot use them; Stop always works. **Changed from the descriptions:** a file Confirm compares the screen except a band around the pointer, so a hover highlight in Explorer does not cancel it, and the files' size and time must also be the same; the old PowerShell scripts for zip and selection were kept, as they were tried before; timers count by the calendar, so they ring after sleep, and late ones say so; the undo of a half-done action is kept; the window has its own Edge profile in Mikuda's job, so it ends with Mikuda; brains get no file tool; the app list comes from the Start menu and apps open by their Start menu entry, never by path; `do` refuses while Mikuda runs; the voice switches in the window count at once. **Left for later:** a real window (8), settings by window (9), Mac and Linux file actions (N8, N9) |
| 2026-12-18 | N7 | Live tests start, one step at a time, listed in [live-tests.md](live-tests.md). The other Mikuda, from another folder, was closed first. **Passed on the user's computer:** 1 (start), 3 (watchers: never which key), 4 (window list), 5 (`try notepad` with বাংলা and an emoji), 6 (taking over by key, click, scroll and mouse), 7 (Esc twice during a drag, nothing stuck), 8 (Confirm, Cancel, time over), 9 (second monitor). So Windows `Abilities` is switched on: see, control, watch the user |
| 2026-12-18 | N7 | **Fixed with a test first:** the brain picker in the app window closed as soon as it opened, because each news check switched it off while it had focus. **Seen working:** the app window opens in Edge; typed "open calculator" was understood and refused while `Abilities` was "no". **Not tested yet:** the icon (2), the name check on a real "Send" button (needs a brain), switching, minimizing and closing windows, scaling 150% and 200% on its own |
| 2026-12-18 | N3 | **Passed on the user's computer:** live tests 10 to 14: every state in `demo`, dragging, X, the remembered place, typing বাংলা and an emoji, the cursor. **Changed after the user's check:** the bar hung out to the left of the character, because its right end was pinned to keep Stop still. Now it sits in the middle under the character, and every bar with Stop is 370 wide, so Stop still never moves; near a screen edge it slides inside. Tested first. The new place was drawn to a picture and looked at, **not yet seen on the real screen** |
| 2026-12-18 | N7 | The user said every other live test passed: 2 (icon), 15, 16 (Claude Code types in Notepad), 21 to 23 (voice), 24 to 35 (instant commands typed and by voice, files, timers, app window, `run.bat`, `doctor`, `do`, memory). These are ticked on the user's word; the memory number was not written down. **Not done:** 17 (no `ANTHROPIC_API_KEY` on this PC), 18 (no local model chosen), 19 and 20 (Claude Code's settings do not name this Mikuda; Codex still names the old version's program). The name check on a real "Send" button was not tried on its own, so that N2 line stays open |
| 2026-12-18 | N7 | **Asked for by the user, put in section 4 for later:** tap to talk, the name needed while the PC plays sound, choosing the microphone, "what is this reel saying?" from the PC's own sound, and finding files by words. **Refused:** confirming by voice ("ok, delete"), as it would weaken safety; a real click stays the only yes |
| 2026-12-18 | N7 | **License:** the user chose MIT (`LICENSE`, `Cargo.toml`). `THIRD-PARTY-NOTICES.md` lists the 131 libraries for Windows, Mac and Linux with their own license texts, taken from their packages, and the parts downloaded separately (llama.cpp, whisper.cpp, `base.en`, sherpa-onnx, ONNX Runtime, Kokoro). All are MIT, Apache, BSD, Zlib, Unicode or IJG; `self_cell` and `r-efi` also offer GPL or LGPL, and are used under Apache or MIT. `harfrust` and `r-efi` ship no license file; their license is named. **Not checked:** the downloaded parts' notices are kept in the data folder, not yet shipped with the program (needed for an installer, N8 and N9) |
| 2026-12-18 | N7 | **Asked for by the user, put in section 5 for later:** a repeat mode that does a task again and again with no model, so no tokens are spent |
| 2026-12-18 | N7 | **Left open by the user's choice, to check later:** connecting Claude Code and Codex to this tool server (Codex still names the old version's program), live tests 17 to 20, seeing the centered bar on the real screen, the name check on a real "Send" button, some days of use with only this Mikuda, and the separate comparing chat. N7 stays 🟨; work moves on to phase 7 |
| 2026-12-18 | F | **Planned with the user, not built:** phase F, fast cloud (section 6), after looking at OpenAI Skydive, Qwen Live Harness, Gemini Live and Holo3.1. The user chose cloud brains, not a local model, for speed. Test tasks 11 (cat videos into a Google Sheet) and 12 (an app never used) added. Nothing measured yet |
| 2026-12-18 | F | **Asked for by the user, added to F:** live steps (F9) and changing course by voice (F10) |
| 2026-12-18 | F2 | Built: `System::things` asks Windows (UI Automation, one call with a cache, on its own thread, at most 0.7 s and 400 things) for the front window's buttons, links, fields, menus, tabs, list items, cells and text, with their places. Every picture to a brain now comes with this list: kind, name in quotes, and the middle as x, y of that picture; nameless and off-screen things and text that repeats what holds it are left out, at most 9,000 characters. The brain is told to click at those places and to look with size 1568 when the job is about how something looks. The brain picker now says that text of the screen goes to the cloud as well. New command `try screen-text` (only reads). Mac and Linux say "none" for now. On Windows: format, lint, 183 tests and release build pass; lint also passes for the Mac target. No new library; the program stays 5.5 MB. **Not tested:** anything on the real screen (live tests 36 and 37): whether Chrome, Sheets and Adobe apps give their things, how long the call takes, and whether it makes the brain faster or more exact; the Linux lint and the GitHub builds of this commit. **To watch:** the list adds up to 0.7 s to each picture; a window that never answers keeps the list thread busy, and later lists are then skipped |
| 2026-12-18 | F3 | **The user tried F2:** YouTube opened faster, but "copy the link" took 8.4 s with 4 replies and "paste it in a new tab" 9.1 s with 5 (Claude Code, from `task-times.csv`). Why: it looked before every shortcut, sent one action per answer, and got full-size pictures. **Built:** keys need no picture, so shortcuts need no look first (Mikuda looks itself, without sending it, and every check still runs: a risky key still asks Confirm, test); the action `steps` does up to 10 actions with one answer, only the first may point, each later one waits for the screen to settle, and a refused step or a window no step asked for stops the rest (tests); the brain is told to be quick and use both; Claude Code pictures are at most 1568 on the longest side, the size Claude uses anyway; the list of things is made while the picture is shrunk. Format, lint (Windows and Mac), 187 tests and release build pass. **Not tested:** whether Claude Code really uses steps and skips the look; the times. **Expected:** copy the link and paste it in a new tab with 2 replies each. **Still slow, next:** Claude Code starts again for each message (F5) |
| 2026-12-18 | F11 | **Asked for by the user:** work memory. **Built:** `src/notes.rs` keeps, while Mikuda runs and never on disk, the pages opened or seen (title and address, each page once, at most 30) and text typed or pasted (at most 10, 300 characters each). Each request to a brain gets the notes, marked as content, not orders; the past keeps only the request. Links in the list of things now say where they go, and a browser's address bar its page, read from Windows (Value pattern), never the clipboard; no other field's text is read. A page opened from a listed link takes the link's name as title. "Forget that" (the whole request) clears the notes, the past and the Claude Code session; another brain clears them too. The brain is told the short ways: open addresses directly (https://sheets.new, a search address), open several links in one act with steps, paste all rows into a sheet at once. Format, lint (Windows and Mac) and 191 tests pass. **Not built:** the release, as Mikuda was running. **Not tested:** whether Chrome gives link addresses and the address bar through Windows; whether the brain uses the notes and pastes rows that Sheets splits; times (live test 38). Copied text is not noted: the clipboard is never read |
| 2026-12-18 | F5 | **Built, Claude Code part:** Claude Code starts once, when Mikuda starts if it is the chosen brain, and stays open: each message is written into it (`--input-format stream-json`), one session, one conversation. The tool server keeps a seat open for it; it may act only while one of the user's requests sits in the seat, with that request's hands, and gets "that work is over" between requests (tests). Stopped, taken over or broken: the program is ended at once, as before, and the next message starts it again in the same conversation. "Forget that", "new session", "clear the session", "start over" and the like end it and start a fresh session; another brain ends it too. Format, lint (Windows and Mac), 193 tests and release build pass; this Claude Code version lists `--input-format stream-json`. **Not tested:** the real Claude Code with it (live test 39): whether it stays open and answers each message, and how much faster the first action is. **Not built:** Codex staying open, prompt caching for the Claude API |
| 2026-12-18 | F12 | **Asked for by the user:** the brain uses the shortcuts of whatever app is in front. **Built:** the list of things shows a thing's own shortcut when Windows gives one (accelerator key), and the brain is told to use the app's shortcuts before clicking, the browser tab keys, and several keys in one act. The rule that the 4th same action in a row is refused (`safety.md` section 9) is kept, so closing 5 tabs takes 2 answers; the brain is told the limit. Format, lint (Windows and Mac), 194 tests and release build pass. **Not tested:** which apps give shortcuts through Windows, and whether the brain uses them (live test 40). **For the user to decide:** whether a planned `steps` list may repeat the same keys more than 3 times |
| 2026-12-18 | F5 | **Asked for by the user:** a long session must not get slow or costly. **Built:** after each Claude Code message Mikuda reads how many tokens the session carries (input, cache read and cache written, from `message_start`). Above 50,000 (now 150,000, see below), or after 30 minutes with no message, the next message starts a fresh session. The fresh session gets the work memory (it lives in Mikuda) and the last 3 requests and answers as plain words, quoted, at most 500 characters each, with no pictures. Format, lint (Windows and Mac), 195 tests and release build pass. **Not tested:** live test 41; whether 50,000 and 30 minutes are good numbers |
| 2026-12-18 | F5 | **Tried by the user:** "Started a fresh session" showed almost every time. Claude Code's own logs (token counts only) showed why: each step with a picture and its list adds about 3,000 tokens, so 50,000 came after 17 to 23 replies, about a minute. **Changed:** the limit is 150,000 (cached reading keeps that fast), and the bar no longer says it. Format, lint and 195 tests pass |
| 2026-12-18 | F13 | **Asked for by the user:** Mikuda reads what is in the window itself and acts without thinking when it can. **Built:** `src/instant/direct.rs`: after a verb (open, click, play, press, select, choose, tap, watch, go to, show), the words that name a thing, without empty words; a thing matches when it is a link, button, menu item, tab, list or tree item (never text, fields or check boxes) and has every word (cats = cat); one word only names a thing of at most 3 words; the same link twice counts once; with several, only a name that is exactly the words asked for. Then it reads the window again, clicks the middle Windows gives, and says "Opening …" and "Opened …"; the name check and Confirm for risky names run as always (test: "click delete account" asks). Not sure, refused or no match: the brain does it, as before. Times are written as `direct`. Every request to a brain now comes with the facts and the list of things from a picture that is not sent, so the brain may act at once; the picture is sent only when it looks. The links of the last page seen (at most 20) go into the work memory. Format, lint (Windows and Mac), 202 tests and release build pass. **Decided by Claude, for the user to check:** the screen list goes with every request, also a question that needs no screen, so its text reaches the cloud brain more often. **Not tested:** live tests 42 and 43: wrong clicks in real pages, and the time saved |
| 2026-12-18 | F5 | **Tried by the user:** "open 5 videos in tabs" kept "thinking" for 37 and 48 s. Claude Code's log showed why: `ENOTFOUND api.anthropic.com`, the internet or DNS was down, and Claude Code retried quietly up to 10 times with longer waits. Checked a minute later: the server was reachable again. **Built:** Claude Code's retry and error lines are read; the bar says "I cannot reach Claude. Check the internet connection. Trying again." (or the plan limit), and after 3 failed tries the request stops with that reason and Claude Code is ended, so the next message starts it again. Format, lint (Windows and Mac) and 202 tests pass. **Also done for the user:** DeskDive no longer starts: it ran as the "deskdive" tool server of Claude Code (user settings) and Codex (`config.toml`, backup kept); both entries removed, its processes stopped; Windows had no start entry. Its folder was not opened or deleted. **Not tested:** a real outage with the new lines |
| 2026-12-18 | F3 | **Built, second part:** in `steps`, a click may give only its name, no x, y: Mikuda finds it in the newest list (exact name first, else one clear match as strict as the direct lane; two different things with that name, or none, stop the steps and the brain gets the picture). Each step may have `expect`: a few words that must then be in the window title, the page address or a name in the list. Mikuda checks them itself, waits up to 3 s for a page to load, and stops the rest when they do not show, with the picture. A window that the step's check named may come to the front. When the last check holds, the answer has the facts and the list but no picture (the brain may still look). Field contents are still never read, so a check cannot see what a cell or box holds. Safety unchanged: a click by name is an ordinary click with the real name from Windows, and every check and Confirm still runs. The brain is told to use both. Format, lint (Windows and Mac) and 206 tests pass. No new library. **Not tested:** live test 44: whether Claude Code writes checks and clicks by name, and how many replies it saves |
| 2026-12-18 | Rules | **Decided by the user:** a roadmap item is ticked when it is built and its unit tests pass, with the live test that checks it; `live-tests.md` says what was tested live (✅ passed, ❌ failed, ⏭ skipped, ⬜ not tried), and a phase is ✅ only when its live tests pass. CLAUDE.md and section 1 changed to match. Ticked as built: F2, F3, F11, F12, F13. F5 stays open until Codex and the Claude API part are built. None of these is tested live yet (live tests 36 to 44 are ⬜) |
| 2026-12-18 | Rules | Older lines brought in line with the new rule: the N2 safety line, the N4 brains line and F4 ticked as built, each naming its live tests. Still untested live: the name check on a real button, the Claude API, the local model, the tool server from Claude Code and Codex, and the F4 short ways |
| 2026-12-18 | F9 | **Built:** `src/live.rs` makes short words from each action itself, with no model trip: "Opening \"youtube.com\"…", "Clicking \"Export\"…", "Typing \"hello\"…", "Pasting 4 lines…", and in a list of steps "2/5 …". When a step ends the bar shows "✓ 2/5 Clicked \"Export\"", a failed or refused one "✗ …" with the reason in plain words (at most 90 characters), and a check that waits "Waiting for \"…\"…". After a list: "✓ All 5 steps done in 3.2 s". Steps are shown on the bar (a new `Display::step`), never spoken; the brain's own words still replace them when it talks. Done and failed steps also go into the app window as notes. Names and text inside a step come from the screen or the brain, so they are quoted and cut to 40 characters. Format, lint (Windows and Mac) and 211 tests pass. No new library. **Not tested:** live test 45: how it looks and reads on the real bar (the ✓ and ✗ signs come from the system fonts), and whether it changes too fast to read |
| 2026-12-18 | F10 | **Built:** a request said during work changes course (`Guard::change_course`, which replaces `make_way`). While an action runs, that action finishes (never half a click or half a word), no other action starts, and the work ends at the next step; the bar says "Changing course after this step…". While the brain thinks, or a question waits for Confirm, it ends at once. Stop, Esc twice, taking over and time limits still end it at once (test). `safety.md` section 6 and `voice.md` section 1 say so. Hands keep what each action did ("Opened \"youtube.com\"", at most 30). A brain request that ends unfinished (changed course, taken over, stopped or a problem) is kept with what it did, and the very next request within 10 minutes gets it: what it was, how it ended, what was already done, and "go on from there, do not start over, undo nothing unless asked; if it is about something else, do only this request". A chain of changes keeps all of it. "Forget that" drops it. Task times write "changed course". Format, lint (Windows and Mac) and 217 tests pass. No new library. **Found:** pressing the talk key while Mikuda acts is a key press, so by the safety rules it is taking over and pauses at once; it is kept that way. Changing course without a pause works with the wake word ("Hey Mikuda, …"); with the talk key the brain still learns what was done. **Not tested:** the worker's part as a whole (no test brain runs the worker; its pieces are tested), and live test 46: whether the brain really goes on instead of starting over. **To watch:** a very long typing action finishes before the change |
