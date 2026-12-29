## Cove 0.14.35

- **PDF pages should show up and zoom sooner.** After a very fast scroll through heavy pages, Cove draws the page in front of you first, and opening a PDF without a table of contents no longer waits while Cove looks for headings. Pages with photos use a quicker JPEG reader, scans saved as JPEG 2000 use several processor cores, and pages in print colors (CMYK), losslessly packed scans, and zoomed pictures all take less work for the same image, so they should appear and zoom sooner.
- **Photos should open, browse, and copy with less waiting.** Everyday JPEG photos open with a quicker reader on two processor cores (damaged, progressive, and CMYK photos open as before). Moving through photos in a folder prepares the next photo ahead so Next should show it right away, and pressing Next or Previous twice quickly counts both. When you copy or drag out a large photo, the window no longer stands still while Cove prepares it.
- **Find in scanned PDFs reads up to four pages at once.** With "Recognize text in scanned pages" on in Settings, Find uses Windows' own reader on up to four scanned pages at the same time while keeping results in page order, so searching scans should finish sooner. Quitting Cove while a scan is being read should also wait less.
- **Printing prepares the next page ahead.** While the printer takes one page, Cove prepares the next, and pages without color use much less memory, so printing should move along sooner.
- **Notes and long Markdown files should respond sooner.** With the Highlights and Notes sidebar open and many notes in a PDF, drawing a stroke or clicking a note should feel quicker. In long Markdown notes, scrolling, typing in Split View, and pressing Enter near the top should respond sooner, and the first letter after a pause should appear right away.
- **Screen drawing and the Start screen do less work.** Page and note text and full windows of page pieces go to your PC's graphics card in fewer steps, turning a window into a tab takes less work for its moving preview, and previews of your recent files on the Start screen should fill in sooner.
- **Find in Markdown Split keeps the page in step.** When you search a Markdown note in Split, the page beside the editor scrolls to the match and highlights the current one just as in Preview. If the match is in something the page doesn't show, such as a link's address, the page goes to that paragraph without marking a current match.
- **Typed signatures keep the same letter height and whole last letter.** Typed signatures are now placed with the same letter height no matter how short or long the name is (any size you set by hand stays), and creating one no longer cuts off the end of its last letter. Earlier typed signatures stay as they are until you create them again, and drawn or photographed signatures are unchanged.
- **Drop several pictures from the web at once.** Dropping more than one web picture together, including alongside files, now brings all of them in order instead of only the first. In Markup, each lands a little beside the last.
- **Bookmarks files switch cleanly and lists stay intact.** Changing the Bookmarks file in Settings now copies your bookmarks and note folders to the new location, or uses a bookmarks file already there as it is, and open PDFs show that file's bookmarks at once while leaving its other bookmarks alone when you add, rename, or remove one. Separately, one damaged entry no longer makes your list of bookmarks, note folders, or signatures look empty.
- **Edited photos keep captions, comments, and print size.** Saving an edited JPEG or PNG photo keeps its captions, comments, and print size.
- **Remove Location Info is more thorough.** Photos whose location you removed with an earlier version can still hold a place, so open them and check Location in the Inspector. If Remove Location Info is still offered, use it before sharing them again, and replace copies you already shared if the place matters. Cove may not recognize every place a file can hold, so the Inspector alone cannot prove an old copy has no location.
- **Photos in Markup follow the text-recognition setting.** A photo in Markup is now read for text only when "Recognize text in scanned pages" is on in Settings, so Find won't match words in the photo while it is off, though Find outside Markup still reads it. Separately, if you add a mark to a photo while Share is preparing a copy, that mark is included too.
- **Typing in another tab is no longer left out.** If you are still typing in another tab or window of the same PDF, Print, Export, Copy Pages, and dragging the title or pages out stop and tell you to finish there first, while Combine Files brings those words along. Print also waits for an Undo or Redo pressed a moment before.
- **Undo and Redo wait while pages change.** If you press Undo or Redo while pages are being added, deleted, moved, or turned, Cove remembers one press and carries it out as soon as the pages are ready instead of ignoring it.
- **Close Other Tabs asks about one tab at a time.** When several other tabs need an answer before closing, Cove asks about them one by one.
- **HTML in Markdown handles < and > inside quotes.** HTML in a Markdown note with `<` or `>` inside quotes now shows right.

## Cove 0.14.34

### In brief

Cove 0.14.34 closes security faults when opening PDFs and strengthens redaction, password exports, clean copies, and page deletion. It also fixes Split View forms, waits for recent edits before closing or exporting, and improves notes and photos.

**What you should do if you used an earlier version (0.14.33 or older):**
- **Password-protected PDFs exported in Cove:** Export them again from the original with a password in this version and replace the old files (re-saving does not help, and sent copies stay weak, though passwords were never given away). Files locked by other apps are not affected.
- **Redacted PDFs you shared or kept:** Redact them again from the original and replace or re-share the old copies; earlier versions could leave markup, form answers, screen-reader text, off-screen pages, letters beside a mark, or words in background patterns, see-through masks, or text shown as blank space.
- **Chosen pages taken from a private PDF:** If you exported, dragged, copied, or moved pages from a private PDF, make the copy again from the original and replace or re-share it; earlier versions could carry unseen images from other pages (picture exports were not affected).
- **PDFs where you deleted private pages:** Delete those pages again from the original and replace or re-share the copy; pictures from deleted pages could remain in some PDFs (re-saving in this version does not clean an old copy).
- **Clean copies you shared or kept:** Make them again from the original; earlier versions could still hold words from a removed note.
- **Flattened copies:** Compare earlier copies with the original and export again if any picture, word, or answer is missing or wrong, or if hidden notes appeared.
- **Forms filled in or graded side by side in Split View:** Check those fields for missing or wrong entries.

### Grading and forms

- **Click once to fill in Split View forms.** Clicking a text field or drop-down on the other side of Split View opens it right away instead of only switching sides, where typing was ignored and Tab could overwrite another field. Split View also warns if the inactive file cannot save, its divider follows the pointer after opening a PDF into the empty side, and a very narrow Split View no longer closes Cove.
- **Symbols and international names show in form answers.** Fields and drop-downs display ✓, ≤, α × β, CO₂, Ł, and Chinese or Japanese names; re-enter any earlier field that still looks blank.
- **Flattened copies match what you see.** Export Flattened Copy keeps page pictures and words in rare PDFs, matches Cove's form answers, and keeps hidden layers hidden. Other exports and your original were not affected.
- **Tools, Undo, Space, and Delete stay put.** Bringing Cove forward with the Pen leaves no dot (drawing with that press still draws). Closing dialogs no longer sticks Hand on, and Ctrl+1 to 8 or the Split View shortcut no longer makes Cove ignore marks or typing. In Find, page numbers, file names, photo details, or the Assistant, Ctrl+Z leaves the document alone until clicked, Space stays in text fields, and Delete leaves selected marks alone while a Highlights and Notes or Bookmarks menu is open.
- **Consistent tool names.** Crop, Select Area, Note, Sign, and other tools use one name across toolbars, menus, and Settings > Shortcuts; Ask in a photo's menu names your chosen app.

### PDFs

- **Page commands act on the page shown.** Returning to a tab left on a later page no longer runs Rotate or Delete on that hidden page while showing page 1. In rare PDFs with wrong page counts, changes also act on the visible page. Check PDFs where you rotated or deleted pages.
- **Deleted pages and clean copies leave less behind.** Saving after deleting a page cleans out its own pictures, form answers, and screen-reader text (shared items, some special form copies, bookmark titles, and earlier versions on your PC can remain). Undo restores the page while open; after closing, use File > Revert To. Export Clean Copy strips hidden note words too and appears in Page Tools (which says Copy Page or Copy Pages to match your selection).
- **Password-protected PDFs keep every page.** Saving markup keeps text intact; if an earlier save looks blank, use File > Revert To from before that save (later markup is lost). Rare password-protected PDFs that opened blank now open and save normally; if saved earlier, use your original.
- **Damaged and unusual PDFs keep your newest work.** Cove keeps your newest pages and marks when opening or saving slightly damaged PDFs, or reports the failure while keeping your work open; check damaged PDFs you marked up before. Single-page PDFs with no page list now open, and Revert To works right after a save.
- **Dragged, pasted, and exported pages go where you expect.** Dragging pages to another Cove window copies them unless you hold Shift on drop, Ctrl+V pastes pages only while last copied, and pasted or dropped files land on your chosen page in order. Exporting chosen pages writes only those picked or cancels if deleted; check chosen-page exports made while adding pages.
- **Paste files from File Explorer with choices.** Copy files in File Explorer and press Ctrl+V to open them in tabs, windows, or Split View, add them to the open PDF, combine them into a new PDF, or paste one picture onto the page or photo. For a copied photo, Paste is in the menu too.
- **Large pages export as pictures.** Pages such as 11 × 17 in no longer stop a 600 dpi export; Cove names any page that is too large. Export also notes that unapplied redaction marks leave text under them visible.

### Notes

- **More Markdown and HTML shows accurately.** Numbered checklists show boxes, HTML struck-out words, boxes, pictures, and list marks appear, and `---` or `+++` dividers no longer hide text (your words stayed in the file). Superscripts, subscripts, formulas, and diagrams read more accurately, while more deeply nested formulas and many unsupported items show their source. Click the top line for hidden document information; web pictures are never downloaded.
- **Printing and exporting wait for local pictures and tables.** Both wait for local pictures, diagrams, and tables and warn if a picture cannot show; Export also warns when a very long note must scale down.
- **Typing, scrolling, and selections stay intact.** Typing stays during outside-change prompts, canceling a multi-note close still asks about every unsaved note next time, and unsavable notes offer a copy in another folder. Wide tables and code scroll by their bars with the Laser Pointer on, and right-clicking the bar beside selected words offers Copy.

### Photos

- **Photo details and Photoshop layers stay safe.** Edited photos keep color profiles, dates, cameras, and long captions (including PNG notes), or ask to export a copy instead of overwriting the original. Photos with damaged color profiles save again, missed keywords and places appear, Photoshop-layered TIFFs stay untouched unless exported, and unreadable details warn they may hold a location.
- **One unsavable photo keeps other photos' edits safe.** Cove saves other open photos first, names the failing one, and drops only its edits on Close Without Saving. Descriptions and keywords are no longer editable for unsupported formats such as HEIC and TIFF.
- **More drawings and photos open properly.** Many undamaged SVGs (such as Matplotlib, Illustrator, and older drawings), more TIFFs, and some animated WebPs open properly, and a dragged `.jpe` or `.jfif` counts as a photo. In a PDF, one damaged picture no longer hides the rest of the page, and two pictures no longer swap colors. An SVG with an enormous photo now warns instead of leaving it out without a word.

### Safety

- **Safer when opening PDFs, drawings, and photos.** Damaged or purposely harmful PDFs could close Cove, freeze it, exhaust your PC's memory, or corrupt Cove's memory; damaged drawings or photos could also close, freeze, or exhaust memory. PDFs or photos dated before 1601 no longer close Cove in Inspector. No one has reported this happening; install this version soon.
- **Redaction cleans more and checks the saved file.** New redactions remove touched markup, links, form fields, replies, hidden images, and screen-reader text (page drawings only when fully covered), plus covered words in see-through masks, text shown as blank space, and most repeating background patterns with no visible copy left. They leave no leftover letters beside the mark and preserve nearby pictures in most PDFs. Before replacing the original, Cove checks the saved file for removed words and refuses to save if any part is unreadable. Apply Redactions runs only when every chosen page is ready; otherwise it warns and changes nothing. If redacting stops partway, Cove saves earlier edits first and blocks overwriting the original so you can close and reopen it (an exported copy from that window may still hold words you meant to remove).
- **What to keep in mind when redacting.** In long PDFs with many drawings, redact fewer pages at a time. Nearby text can shift or change look, and rarely a touched picture changes outside the mark, so check each page afterward. Bookmark titles, document title, subject, keywords, and untouched links or unshared form fields remain, so check those yourself. Hidden link destinations and rarely a hidden page description or table summary remain unseen in the file. Repeating-pattern words stay if another copy remains visible, and rarely in unusual shapes even when covered. For very private pages, export and share them as pictures.
- **Closing, printing, and exporting wait for your work.** Closing waits for exports, renames, and items being added, asking if an added item takes long or keeping the window open for a long export or rename. Marks drawn on a photo or SVG drawing after Close Anyway or while closing ask before closing instead of being lost. Printing and exporting wait for added items and ask if one takes long, photos ask you to try again, and Combine Files stops until the item arrives or alerts another window if it fails after close.
- **Safer renames, sharing, and opening.** Leaving out `.md`, `.jpg`, or `.svg` in Rename adds it back, Revert To versions follow the new name, and rarely an interrupted rename leaves “Recovered file …” instead of a strange name. Share finishes even if you click elsewhere while saving, and sharing copies are removed after a day on the next share or start. Opening a file as Cove quits opens it in a new Cove far more often, and Setup warns when an older Cove is still open.

### Less work

- **Repeat PDF searches do less work.** Repeat searches rescan only changed pages, and blank scans are checked once.
- **Lighter sharpening and background work.** Background tabs stop drawing pages ahead until shown, drops and renames run in the background, and Sharpen does less work for the same image while keeping the Loupe and copied areas sharp.

Cove 0.14.34 also repairs menus (placement, closing on app switch, hiding button names over open menus), windows, turning pictures in Find, wheel glide on key press, large files, signatures, Assistant notices, shortcuts, and pressing Print twice opening one print window.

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
