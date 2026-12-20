# The expert skill: Mikuda as art director

**Status:** the guide and the first 7 recipes are in `mikuda-skills/photoshop-expert` (2026-12-20). This is what they must teach.

## 1. How to work

1. **Study** the banner: size and shape, colours, fonts, light, and what the eye sees first.
2. **List the layers from back to front.** A flat picture does not show its real layers, so this is a good guess, not the truth.
3. **Ask once** for what is missing: words, logo, own photos. If the user has none, use clear sample words.
4. **Pick recipes** for each effect.
5. **Find photos** while the background and text are built.
6. **Send one plan** with all layers, named and in groups.
7. **Look once** at a large picture, beside the original. Fix the biggest differences, at most 2 rounds.
8. **Give** a layered file and a PNG. Say which fonts and photos were used, and their licence.

**Same style, new content.** Never copy another company's logo, name, phone number or photo. Fix spelling mistakes; do not copy them.

## 2. A recipe file

One effect per file, short, in this order: **Looks like** (how to spot it) · **Layers** (back to front) · **Values** (as a part of the text height, so it works at any size) · **Commands** · **Mistakes** (what goes wrong, and the fix).

Example, `3d-text.md`:
- **Looks like:** letters with a thick side, mostly to one direction.
- **Layers:** soft shadow, 12 to 24 dark copies, the front letters.
- **Values:** depth 8 to 15% of the text height, each copy 1 to 2 px further; side colour 35 to 50% darker; stroke about 1.5%; light from the top left unless the photo says otherwise.
- **Mistakes:** depth and shadow going different ways; a side as light as the front.

These values are first guesses. Change them after real tries, and note the day.

**First:** cutout and ground shadow, strip across a title, label box, curved ground, thin grid, dashed arrow.
**Then:** sticker title, 3D text, gold, neon, glass, light behind a person.

## 3. Photos

- Search by **pose, camera angle, light and clothes**: "man sitting front view laptop on lap studio white background".
- Choose: whole body in the picture, plain background, sharp, at least as big as it will be shown, light from the side the design needs.
- Free sites: Unsplash, Pexels, Pixabay. Read the licence at the time and keep the link.
- The user's own photos come first.
- Downloading follows `safety.md`. How Mikuda may save a photo must be decided before P4.

## 4. Fitting it into Mikuda

`src/skills/mod.rs` keeps at most 12,000 letters of a guide and sends at most 5,000 with one request, chosen by heading. Recipes in their own files need new code: send the short method always, and only the recipes the plan needs. First the brain names the effects it sees, then it gets those recipes.

## 5. Test banner 1: "We're Hiring" (do this first)

The pictures are not kept here, as they belong to others. The user has them. This text is enough to build from. Sizes were judged by eye, for 1080 x 1350.

| # | Layer, back to front | What |
|---|---|---|
| 1 | Background | Off-white, about `#FAFAFD` |
| 2 | Grid | Thin pale grey lines, squares of about 70 px, very faint |
| 3 | Ground | Purple circle, about `#3B2C8C`, radius about 1900, its top at y 877 in the middle; a little lighter at the top |
| 4 | Logo | The user's, centred, y 90 to 145 |
| 5 | Title 1 | "WE'RE", extra-bold wide font, `#463A96`, x 308 to 773, y 195 to 279 |
| 6 | Title 2 | "HIRING", same font, bigger, x 216 to 866, y 290 to 411 |
| 7 | Strip | White box over the middle of "HIRING", x 373 to 709, y 331 to 370, with "JOIN OUR TEAM" in purple |
| 8 | Label | Purple box, x 280 to 798, y 425 to 497, with "GRAPHIC DESIGNER" in bold white |
| 9 | Things | Camera on a bendy tripod (left, about x 280), bag and cup, ring light and plant (right, x 660 to 890), all standing on the curve |
| 10 | Person | Sits on the curve with a laptop, legs hanging down over the purple, x 374 to 682, y 568 to 1300 |
| 11 | Shadows | Soft and dark purple: under each thing, and behind the legs |
| 12 | Notes | "Creative Thinking", "Good Design Sense", "Proficiency in" with two app icons; curved dashed arrows from the person |
| 13 | Left text | White: place, a thin line that fades out, "Send Your CV", a big phone number. From x 56, y 1062 to 1250 |
| 14 | Right text | "SALARY" in yellow, "Best in Industry" in bold white. From x 759, y 1170 |

Fonts: a wide extra-bold such as Syne or Unbounded for the title, Poppins for the rest. Check they are there.

**What makes it work:** one colour, a huge title, and a person who breaks the line between white and purple.
**The original wrote `WE"RE`.** Write "WE'RE".

## 6. Test banner 7: "Portfolio" (later, harder)

For 1080 x 1920, white background.

- **Title:** "PORT" over "FOLIO", blocky letters, lime `#C8FF00` and yellow `#FFF000`, turned about 5° up to the right.
- **Sticker look:** one thick near-black shape behind both lines, following their outline; thin darker lines inside the letters for depth.
- **Small words** above and below in black, one on its own black sticker. The original is in Malayalam: check the font can write the user's language.
- **Boxes:** two wide light-grey boxes with round corners and a thin line, one above the person's head and one behind the shoe. Icons, three short points, a dark blue "JOIN NOW" button.
- **Person:** sits on the floor and holds a laptop, with one shoe very near the camera. In front of the boxes, with a soft floor shadow.

**The big shoe comes from a wide-angle photo, not an effect.** Without such a photo the design does not work, so find it first.

## 7. Getting better

After each banner: ask what is wrong, fix the **recipe** and not only the banner, and note it in the log. Save a good banner as a template, so next time only words and photos change.
