Figma, the design app, on Windows: the desktop app or a browser tab whose title ends in "Figma".

## Always
- Fastest way to make anything with more than 3 shapes: write it as SVG code and use the action paste on the canvas (press Escape twice first, so no text is being edited). Figma turns pasted SVG code into normal layers: exact places, colours, stroke widths and text. For anything big, paste it in parts of the same svg size, one act for each part, all in one answer, so the person sees it grow. Give the svg tag xmlns, width, height and viewBox; use rect, circle, line, path, g with an id as the layer's name, and text with font-family Inter. No script, no CSS, no outside pictures. If the code shows up as plain text, undo it and draw with the tools. If only its texts are missing, add them with T.
- Tools: V move, F frame, R rectangle, O ellipse, L line, P pen, T text, H hand. There is no key E. Esc ends a tool. After each shape the tool is V again, so press its key before every drag, or the drag moves what is there.
- Many at once: shift+click more layers, or Ctrl+A inside a frame, then set the fill, stroke or size one time for all.
- Shift+1 fits everything; Shift+2 fits the selection. Ctrl+/ finds any command by name. Ctrl+Z undoes.
- Work on a copy when changing the user's own design: Ctrl+D. Never delete the user's frames unless asked to.
- End with one large picture, and fix what does not match in one act.

## Copy or recreate a reference, screenshot, image, dashboard, page or app, same as it is, or make a new design based on it
The person watches, so something new must show every few seconds. Do all of this, in this order, in 4 answers:
1. Look with size 1568, with the whole reference in view.
2. In one answer, two calls. First measure: an area for each main part (its colours), points on lines and borders (thick or thin), a small area around one text of each size (its height and how thick its letters are). Then one act with steps: Escape twice; paste the empty page, an SVG with one rect in the main background colour, 1440 wide for a website or Windows app, 1512 for a Mac app, 390 for a phone, in the shape of the reference; click X-position by name, keys End, type +1800, Enter, so it stands beside the reference; keys shift+2.
3. In one answer, 6 to 10 acts, one for each part, from back to front: colour sheet, sidebar, top bar, then each card, chart, table or list. Each act has the steps Escape, Escape, paste of one SVG. Do not move the view between them. Every part's svg has exactly the same width, height and viewBox as the page, so it lands in its place; inside is one <g id="Sidebar"> with the part's plain name and only that part's shapes. Keep each under 2500 letters. The colour sheet is a small SVG of its own, a 96 by 96 square for each colour with its hex below it; after its paste: click Y-position by name, keys End, type - and the page's height, Enter.
4. Look with size 1568 and fix what differs in one act.
- Scale: the page's width divided by the reference's width on the screen; multiply every measured size by it. Letters such as H are about 0.72 of the font size; thick letters need font-weight 600 or 700, thin ones 400.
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
