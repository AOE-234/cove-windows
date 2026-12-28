## Cove 0.14.34

### Improvements

- **Export Clean Copy is in Page Tools too.** The menu also says Copy Page or Copy Pages, depending on how many pages you picked.
- **Paste a photo you copied in File Explorer.** Paste is now offered in the menu as well, not only with Ctrl+V.
- **Large pages export as pictures.** Pages such as 11 x 17 inches no longer stop an export at 600 dpi. If one page is too large, Cove names it.
- **Notes that cannot be saved.** If a Markdown note cannot be saved, Cove offers to save a copy in another folder.
- **Export is clearer about redaction.** It now says that what lies under redaction marks you haven't applied yet stays visible.

### Bug fixes

- **Marks drawn while a window closes are not lost.** If you drew on a photo or SVG drawing while its window or tab was closing, those marks could go without a question. Now Cove asks about them too.
- **Closing waits until your files are done.** Cove finishes exports, copies and renames before a window closes or Cove quits. If an export fails, the window stays open and says why. If Combine Files fails after you closed its window, another window tells you.
- **Split View tells you about both files.** If the file on the side you are not using cannot be saved, Cove now says so. The divider also follows the pointer after you open a PDF into the empty side.
- **Renamed files keep their type.** Leave out .md, .jpg or .svg when you rename a note, photo or drawing, and Cove adds it back. Earlier versions in Revert To also follow the new name if they could not be moved at once.
- **A space you type stays in the field.** After you used a button with the keyboard and clicked into a field, a space could press that button again. In a photo's details that could remove its location.
- **Delete leaves your mark alone while a menu is open.** With a menu open in Notes or Bookmarks, Delete no longer removes the mark selected on the page.
- **Very old dates no longer close Cove.** A PDF or photo dated before 1601 could close Cove when its details were shown.
- **Photo details are kept and shown.** A photo with a damaged color profile can be saved again. Keywords and places that Cove missed in some photos now appear.
- **Share reaches the program you chose.** Click elsewhere while the file is still being saved, and it is handed over all the same.
- **Opening a file just as Cove quits works far more often.** Before, the file could go unopened. Now a new Cove opens it.
- **Menus behave.** They open where there is more room and close when you go to another program. Names of buttons no longer show over an open menu, and a key stops the glide of the mouse wheel.
- **Selected words stay selected.** In Markdown, right-click the small bar beside them, and Copy is there. Turning a picture keeps your place in Find.
- **Setup says when an older Cove is still open.** Close that one and open Cove again to use the new version.
- **Copies made for sharing go sooner.** Cove removes them once they are a day old, the next time you share or start Cove.

## Cove 0.14.33

### Bug fixes

- **The Hand no longer stays stuck.** Opening Settings with Ctrl+comma or switching tabs with Ctrl+Tab could leave the pointer a hand in PDFs, photos, SVG drawings and Markdown. Every drag moved the page, and Pen and Highlight left no mark until you pressed Ctrl again.
- **Clicking beside a photo strip or note panel only closes it.** In a narrow window, the strip of photos and a note's Contents or Search Results lie over the page. Before, clicking beside them could also draw, move the picture or follow a link. Now that click only closes them, and Escape closes the strip of photos.
- **Select words on the other page in Split View on the first drag.** In PDFs and Markdown, dragging over words on the page you are not using used to only bring that page into use. Now it selects the words at once, and the page comes into use when you let go.
- **Markdown's split button turns only that note's split.** While you edit a Markdown note in Split, the button beside Preview used to open Split View with two files side by side. Now it turns only that note's split sideways or upright. In a window too narrow for it, the button is not shown.
- **Page Layout choices work, and Hide Sidebar appears only when needed.** In a PDF's More menu (⋯), Hand and Cursor under Page Layout now work. In the menu, Hide Sidebar is offered only while a sidebar is showing.
- **Damaged PDFs are safer to open.** Cove handles more damaged PDF files safely when you open them.

## Cove 0.14.32

### Bug fixes

- **Customize Share Menu opens as it should.** Opening it from Settings could close Cove.
- **Pages glide on when you let go.** Drag a page with Ctrl or the Hand and let go while it is moving, and it glides on instead of stopping dead.
- **Redactions take notes, marks and form answers too.** Any note, highlight, stamp, drawing, link or form box a redaction touches now leaves the file for good, even if only part of it is covered. Its replies and hidden copies go with it. Before, their words could stay in the saved PDF. If you shared a redacted PDF that had any of these under a mark, redact the original once more and send the new file.
- **Form answers that repeat are cleared together.** If a redacted box shares its answer with other boxes, those turn blank, so the answer is not left on another page. You can type in them as before.
- **Redactions remove more of what they cover.** A drawing completely under a mark leaves the file too. So do hidden copies of a covered picture, the page's stored thumbnail, and the words that describe a covered drawing.
- **A redaction that cannot finish stays out of your file.** Cove now saves your other changes first, then redacts. If a damaged PDF stops it partway, Cove says so and the file stays as that save left it. If another program has the file open, nothing is redacted and Cove tells you.
- **Damaged PDFs and pictures are safer to open.** Many broken files that could freeze or close Cove now open or are turned away. One damaged mark no longer hides the rest of a page's notes.
- **Moved pages are never lost on the way.** A page you drag to another PDF leaves the first one only when the second one has it.
- **Every save checks more.** Before Cove replaces your PDF, it checks that each page kept its place, turn and size. A picture that cannot be sharpened no longer keeps your grades from being saved.
- **Find in PDFs is quicker the next time.** Cove keeps the words it has read.

## Cove 0.14.31

### New features

- **Go back to an earlier version of a Markdown note.** Cove keeps what the note said before the first save each time you open it. Choose File > Revert To to pick a version. What you have now is kept as a version first.
- **A small formatting bar while you edit Markdown.** Bold, Italic, Heading and List sit in the bar, and the menu beside them has Code, Quote, Link, Checklist and Divider. Ctrl+B, Ctrl+I and Ctrl+K work too, and Undo takes back one step at a time.
- **Markdown opens for editing where you were reading.** While you edit, click a checkbox in Split or Preview to tick or clear it, then save.
- **Clean Copy.** Choose File > Export Clean Copy, or turn it on in Export, to leave out highlights, notes and other editable markup. Apply redactions first. Unapplied marks come off and reveal the text underneath.
- **Sharpen whole pages and whole scans.** Choose Sharpen Whole Page, or Sharpen All Scanned Pages. One Undo takes it all back, and you can stop at any time. Photos get the same panel.
- **Split View.** Hold a title or tab at a page edge to open it alongside your work. Unsaved edits travel with the open tab inside Cove.
- **Full screen.** Press F11 to switch in or out. Esc closes the current tool or panel first, then returns to the smaller window.

### Improvements

- **Sharpen rescues much worse pictures.** It now works out what went wrong, then undoes it: a figure far out of focus, homework photographed with a shaky hand, heavy JPEG blocks, pale pencil in a shadow, dark slides, and tiny formulas or labels. A small panel lets you pick Auto, Document, Photo or Motion and a strength, and compare with the original.
- **Zoom the page you mean.** With two files or two views in Split View, zoom keys, zoom buttons and the menus follow the page you last pointed at, so a lock or size limit on one no longer holds up the other. On photos and SVGs, the Fit button switches between the whole picture and actual size on every click, on either side.
- **Zoom Lock tells you.** When a locked page won’t zoom, Cove says so and shows an Unlock Zoom button. In Split View it also names the side.
- **Right-click and pan the other page on the first try.** In Split View, one right-click on the page you are not using opens its menu. Drag it with the Hand tool or Ctrl and it moves, while the page you are working in stays in use.
- **A full menu on the second page.** In Split View, right-click words on the second page to copy them, look them up or search the web. A right-click beside a page opens that page’s menu.
- **Movement you can follow.** Switches glide, and the Markdown bars, the questions Cove asks, the menu over selected words and the floating PDF bar slide and fade into place. If animations are off in Windows, they simply appear.
- **Lists and menus that show there is more.** Long lists in Settings, Export and Revert To fade at the edge where they go on. Rename has room for longer names, the color picker is one tidy panel, and Edge Bounce is a switch.
- **Neater words and buttons.** Text sits clear of edges and level with what is beside it: Markdown lists, contents and code blocks, the Inspector, Export, Revert To, Settings and Combine Files. A wrong PDF password is explained right under its field.
- **Long Markdown notes ask less of your PC.** Cove does less work to show or edit a very long note.
- **Typing works the way it does in other programs.** In notes, text boxes, form answers and the Markdown editor, Ctrl+Backspace takes a word, a drag keeps selecting past the edge of the box, and Shift+click extends what you selected.
- **Easier on the eyes in Night and Hearth.** Form answers are typed on the page’s own paper color instead of a bright white box.
- **The Assistant reads your note as it stands.** Ask about a Markdown note and it sees what you have typed, saved or not.
- **Notes and Share.** Choose “less” to fold a note back up. In Customize Share Menu, drag an icon to change its place.
- **English only, for now.** The other languages covered only part of Cove, so windows came out half in English. They return one by one as they are completed.

### Bug fixes

- **Redaction takes hidden words too.** Some PDFs keep a second copy of their words for screen readers. In earlier test versions those could stay in the file after you redacted them. If you redacted such a PDF, redact the original again before you share it.
- **Safer with files from strangers.** A damaged or hostile PDF could crash Cove, hang it, or reach outside its own memory as the file opened. Many such faults in the part that opens PDFs are closed, two with public security notices among them, and only everyday kinds of pictures are read inside a text note.
- **Marks stay on the right page.** While you drag a mark, pages can no longer be turned, moved or deleted under it.
- **The right file, always.** If another program puts a different photo or note under the same name, Cove will not rename it, move it to the Recycle Bin or write over it, and your own edits are kept.
- **Every saved photo is checked.** Cove reads a photo back after writing it and leaves the original alone if anything came out wrong.
- **iPhone photos can lose their place.** Remove Location Info works on HEIC photos now, and nothing else in the photo changes.
- **A clear way out when a save fails.** If a PDF can’t be saved, Ctrl+S opens Export so you can keep a copy. Ctrl+S also saves details you typed in the photo Inspector.
- **Combine Files keeps what matters.** Form boxes keep their fonts and text style, the photo you have open joins the list, and if combining fails while you quit, Cove stays open to tell you.
- **Flatten keeps every mark.** In some PDFs made by other programs, a flattened copy showed the last mark in place of all the others.
- **Find skips words you cannot see.** Words covered by something drawn over them later on the page no longer count as matches.
- **Bold and italic keep every word.** Styling words that were already partly bold or italic no longer drops any of them.
- **Two Pages keeps linked pages level.** Pages that scroll together stay side by side.
- **Safer pictures in Markdown.** A note shows pictures from its own folder and the folders inside it, not from elsewhere on your PC.
- **Split View edges answer.** A click near a page’s edge reaches the page when there is no scroll bar there.
- **Your turned SVG stays turned.** If another program changes an SVG you have rotated but not saved, Cove keeps your rotation.

## Cove 0.14.30

- **First test version for Windows.** Nearly everything Cove does on a Mac works here now, with a few things done Windows’ own way. Keep a copy of files that matter while you try it, and tell us what goes wrong at github.com/AOE-234/cove-windows/issues. Where this page calls something faster, that was measured on a Mac.
- **Every word of a Markdown file shows.** Paragraphs indented with spaces or a tab, words inside HTML tags, words beside a picture and line breaks in a table no longer go missing. A long indented line wraps, so it prints and exports whole. Formulas inside a sentence and emphasized words look the way they should.
- **Big PDFs export much sooner.** Exporting a long textbook no longer holds Cove up, and pages saved as pictures can be drawn several at a time.
- **Less waiting everywhere.** Find keeps up as you type in a long scan, Sharpen finishes sooner on large photos, Start appears without pausing, and long Markdown notes stay smooth while you type and scroll.
- **Marks land where you click.** Clicking right after turning a mouse wheel stops the page at once, so a grade or pen mark no longer lands below the question you meant.
- **Closing keeps your edits.** If Cove cannot save as you close a window, your edits are kept so you can try once more or export a copy.
- **Save problems stay in view.** A message about printing or a link no longer covers up one that says a file could not be saved.
- **Steadier PDFs.** A damaged PDF that gives the wrong number of pages no longer trips Cove up. A password too long for a PDF is refused instead of being cut short. If redactions cannot be applied, Undo and your earlier versions stay.
- **Cropped photos give less away.** Cropping or marking up a photo now also removes the small preview of the original hidden inside the file. Remove Location Info clears every copy of the place.
- **The Assistant no longer sees your folders.** Cove now gives the optional Assistant a file's name instead of its full location on your PC.

## Cove 0.14.29

- **Pages look sharp sooner.** Several cores of the processor can draw a PDF’s pages, so opening, scrolling and zooming show sharp text sooner.
- **Marking keeps up with you.** Pen, highlighter, shapes and both erasers settle on the page sooner, most of all when a page already has a lot of markup.
- **Touch screens and pens.** Swipe to scroll, use two fingers to zoom, and hold for the right-click menu. A pen writes on the page like the mouse, and with a markup tool chosen so does a finger.
- **What you are typing is saved.** A grade, text box or note is saved after a short pause, even while you are still in it.
- **Checks, crosses and formulas reach your students.** ✓, ✗, H₂O, CO₂, Ca²⁺ and ⅔ typed on a page show for whoever opens the file. Cove tells you if a character, such as a color emoji, can’t be drawn.
- **Revert To.** Choose File > Revert To… to bring back an earlier version Cove kept of a PDF or photo. The version you have now is kept too.
- **Safer files.** If another program replaces a file at the moment Cove saves, exports or renames it, Cove leaves that file alone and keeps yours. This covers USB sticks too.
- **A tidier Folder Bar.** A thin coral line under “File 13 of 15” shows how far you are. Click the count to open the file list, and point at an arrow to see which file is next.
- **Bad files don’t stop you.** A damaged, empty or locked file says what is wrong and offers Next File.
- **Fit Width for photos and SVGs.** Choose Fit Width from the zoom menu, the right-click menu or View in the ≡ menu.
- **A grab hand on Ctrl.** Hold Ctrl and drag to move the page.
