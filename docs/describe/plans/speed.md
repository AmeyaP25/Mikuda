# Speed

Aim: faster than by hand, where that is possible.

| Kind of task | Faster than a person? |
|---|---|
| Open an app or website, scroll, shortcuts | Yes. No model is needed |
| Many files at once | Yes, by a lot |
| Something done often | Yes, once it is saved and replayed |
| A new task with reading and clicking | Not at first. It depends mostly on the model |
| Waiting for a page to load | No |

## 1. Three lanes: always take the fastest that can do the job

| Lane | How | Example |
|---|---|---|
| Instant | Fixed commands, no model | "Scroll down" |
| Direct | One decision, then code does all the work | "Zip these" |
| Screen | Look, click, check | "Find the invoice in this app and download it" |

## 2. Targets, from the end of speaking to the first action

| Lane | Target | Old version |
|---|---|---|
| Instant | Under 1 s | 0.4 to 1.3 s, typed |
| Cloud model | Under 2 s | Not measured |
| Local model | Under 3 s | Not measured |

## 3. What makes it fast

| Idea | Phase |
|---|---|
| Wait for hands off only as long as needed, not a fixed time | N2 |
| Start each action as soon as it arrives from the model | N4 |
| Turn speech into text already during the last pause | N5 |
| Instant and direct commands | N6 |
| Keep Claude Code, Codex and the local model running between messages | 7 |
| A small local model that can see, for simple steps | 7 |
| Get a list of buttons from Windows, so the model picks one instead of guessing a place | F2, F3, F8 |
| The best picture size for each brain | 10: `mikuda try sizes` |
| Saved routines | F8: saved steps |

**Phase F** (roadmap section 6) does the cloud parts of this first: the screen as text, a plan in one answer, short ways, warm brains.

The safety check in N2 already asks Windows for the name of one button. Build it so that phase 10 can grow it into the full list.

## 4. Measure, do not guess

- Use the [test tasks](test-tasks.md): the user by hand, then Mikuda.
- Note the time to the first action, the whole time, the number of model replies, and whether it was right. **A fast wrong click does not count.**
- `task-times.csv` notes these for every request, with the picture size and how long Windows took for the list of things. `mikuda times` makes the table from it and from `hand-times.csv`; `mikuda times --since <day>` says what got faster since that day and what did not. Only finished tries give a time.
- Published times of other apps often use a pretend model. Do not compare with them.

## 5. Never give up for speed

Asking first for risky things, Stop, Esc twice, and pausing when the user takes over.
