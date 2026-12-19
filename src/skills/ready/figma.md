Figma, the design app, on Windows: the desktop app or a browser tab whose title ends in "Figma".

## Always
- Make a design by hand with the action design: {"action":"design","name":"Sidebar","steps":[lines]}. Mikuda then drags each shape, types each text and types its exact place, size and colour, while the person watches. Up to 40 lines an act. All numbers are the page's own pixels, from its top left:
  - page 3000 0 1440 900 #F4F6FA: a new page, its X and Y on the canvas, width, height, colour. Always the first line of a new design. Use X 3000 for the first one and 2000 more for each later one.
  - colours #F4F6FA #1B1F2E #3B82F6: a colour sheet above the page.
  - box 24 96 220 640 #FFFFFF 16: left, top, width, height, colour, round corners. A thin line is a box 1 high. oval is the same for circles.
  - text 48 120 22 #1B1F2E bold Sales report: left, middle of the line, size, colour, bold if thick, the words. One line of text each.
  - svg 270 96 <svg xmlns="http://www.w3.org/2000/svg" width="560" height="240" viewBox="0 0 560 240"><g id="Sales chart">...</g></svg>: left, top, then SVG code of exactly that size, for what hands are slow at: icons, gradients, charts, shadows, small texts. Its viewBox is always 0 0 width height. rect, circle, line, path, linearGradient and text with font-family Inter work. No script, CSS or outside pictures.
- Boxes, circles and texts by hand first, from back to front; svg lines after them, as they lie on top and would cover them.
- Tools: V move, F frame, R rectangle, O ellipse, L line, P pen, T text, H hand. There is no key E. Esc ends a tool. After each shape the tool is V again, so press its key before every drag.
- Many at once: shift+click more layers, or Ctrl+A inside a frame, then set the fill, stroke or size one time for all.
- Shift+1 fits everything; Shift+2 fits the selection. Ctrl+Z undoes.
- Work on a copy when changing the user's own design: Ctrl+D. Never delete the user's frames unless asked to.

## Copy or recreate a reference, screenshot, image, dashboard, page or app, same as it is, or make a new design based on it
A copy is done only when everything is in it: every icon, word, line, gradient, shadow, badge, avatar, chart and button. Never say it is a rough copy; finish it.
1. Click the reference, keys shift+2, then look with size 1568, so it fills the picture and small things can be read.
2. Measure, in one look: an area for each main part (its colours), points on lines and borders, a small area around one text of each size (its height and how thick its letters are).
3. In one answer, 5 to 9 design acts, sent one after the other:
   - First: page (1440 wide for a website or Windows app, 1512 for a Mac app, 390 for a phone, in the shape of the reference), colours, then the large areas: sidebar, top bar, cards.
   - Then the main texts by hand: name, titles, big numbers; about 6 to 12.
   - Then one act for each area with its svg: all its icons drawn as paths, its gradients and shadows, its charts, and all its small texts, each word of a menu as a text of its own. Write as much code as the area needs. A card with a gradient comes whole as one svg, with its texts inside, and not by hand.
4. Keys shift+1, then look with size 1568. Compare area by area with the reference, and fix all that is missing or off in one answer. Then look once more.
- Scale: the page's width divided by the reference's width in real pixels; multiply every size and place by it. Letters such as H are about 0.72 of the font size; thick letters need font-weight 600 or 700, thin ones 300 or 400.
- Based on it, not a copy: keep its layout, spacing and colours, and change what the person asked for.

## Frame and size
- Frame: press F, then pick a size on the right (Phone, Desktop, Social media, Instagram post 1080 by 1080), or draw one and type W and H in the right panel.
- Ctrl+Alt+G puts the selection in a new frame.

## Layout and spacing
- Shift+A adds auto layout to the selection. Spacing between items and padding are set in the Auto layout part of the right panel.
- Align the selection: Alt+A left, Alt+D right, Alt+W top, Alt+S bottom, Alt+H centre across, Alt+V centre up and down.
- Ctrl+G groups, Ctrl+Shift+G ungroups.

## Text
- T, click on the canvas, type. Esc leaves the text selected.
- Font, size, weight and line height are in the Text part of the right panel. Ctrl+B bold, Ctrl+I italic.

## Colour and fill
- Fill is in the right panel: click the colour square, or click the hex value and type it, such as FF5A36, then Enter.
- Stroke is under Fill. Effects (shadow, blur) are under Stroke.

## Layers
- The layers are on the left. Ctrl+R renames the selected layer. Ctrl+Shift+H hides or shows, Ctrl+Shift+L locks.
- Ctrl+] brings forward, Ctrl+[ sends back.

## Components
- Ctrl+Alt+K makes a component from the selection. Variants are added in the right panel.

## Export
- Select a frame, then Ctrl+Shift+E opens Export. Choose PNG, JPG, SVG or PDF and the scale.
- Or in the right panel at the bottom: Export, plus, choose the format, Export.
