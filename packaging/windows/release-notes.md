**A test version (beta) of Cove for Windows.** It opens PDFs, photos, SVG drawings and Markdown on 64-bit Windows 10 and 11, and lets you mark them up. For the Mac app, see the [latest release](https://github.com/AOE-234/cove/releases/latest).

It passes its tests on GitHub's machines, which run Windows Server 2022 and 2025. We have not tried it on Windows 10 or 11 itself, and know of nobody who has used it on a PC of their own yet. **Keep a copy of every file that matters while you try it.**

Changes to a PDF, and turning, cropping or color changes to most photos, are saved by themselves into the file you opened. **File > Revert To** brings back earlier versions. Save Markdown with **Ctrl+S**. Markup on a photo or an SVG is kept only if you export or save a copy.

How fast it is on Windows is not proven: there are only single measurements, from machines without a graphics card. The speed work in beta 7 was measured on a Mac, partly with the Windows program's own code run there, and has not been timed on a Windows PC. Tell us how it feels on yours.

### Used an earlier version?

In rare photos, earlier versions—beta 6 (0.14.34) included—could leave a place behind. Open photos you cleared before in this version; if **Remove Location Info** is still offered, use it before sharing again and replace shared copies if the place matters. Cove may not recognize every place a file can hold, so the Inspector alone cannot prove an old copy has no location.

If you used beta 5 (0.14.33) or older, install this version soon—beta 6 closed security faults when opening damaged or purposely harmful PDFs, drawings, and photos (no one has reported this happening)—and also check these files:

- **Password-protected PDFs exported in Cove:** Export them again from the original with a password in this version and replace the old files (re-saving does not help, and sent copies stay weak, though passwords were never given away). Files locked by other apps are not affected.
- **Redacted PDFs you shared or kept:** Redact them again from the original and replace or re-share the old copies; earlier versions could leave markup, form answers, screen-reader text, off-screen pages, letters beside a mark, or words in background patterns, see-through masks, or text shown as blank space.
- **Any chosen pages taken from a private PDF:** If you exported, dragged, copied, or moved pages from a PDF with private pages, make the copy again from the original and replace or re-share it; earlier versions could carry unseen images from other pages (exporting pages as pictures was not affected).
- **PDFs where you deleted private pages:** Delete those pages again from the original and replace or re-share the copy, because in some PDFs pictures from deleted pages could remain in the file (opening and saving in this version does not clean an old copy).
- **Clean copies you shared or kept:** Make them again from the original, because earlier versions could still hold words from a removed note where nobody sees them.
- **Flattened copies:** Compare earlier copies with the original and export again if any picture, word, or answer is missing or wrong, or if hidden notes appeared.
- **Forms filled in or graded side by side in Split View:** Check those fields for missing or wrong entries.

### New since beta 6

- **PDF pages should show up and zoom sooner.** After a fast scroll through heavy pages, Cove draws the page in front of you first, and opening a PDF without a table of contents no longer waits to look for headings. Pages with photos use a quicker JPEG reader, JPEG 2000 scans use several processor cores, and print-color (CMYK) pages, losslessly packed scans, and zoomed pictures take less work.
- **Photos should open, browse, and copy with less waiting.** Everyday JPEG photos open with a quicker reader on two processor cores (damaged, progressive, and CMYK photos open as before). Cove prepares the next photo ahead in a folder so **Next** should show it right away, counts pressing **Next** or **Previous** twice quickly, and prepares copied or dragged large photos without holding the window still.
- **Find in scanned PDFs reads up to four pages at once.** With **Recognize text in scanned pages** on in Settings, **Find** uses Windows' own reader on up to four scanned pages at the same time in page order, so searching scans should finish sooner, and quitting Cove during a scan should wait less.
- **Printing, notes, Markdown, and Start do less work.** Printing prepares the next page while the printer takes the current one and uses much less memory on pages without color. Drawing or clicking with many notes in **Highlights and Notes**, scrolling or typing in long Markdown notes, and filling in recent previews on the **Start** screen should all feel quicker, and page and note text and page pieces go to your PC's graphics card in fewer steps.
- **Find in Markdown Split keeps the page in step.** Searching a Markdown note in **Split** scrolls and highlights the current match beside the editor just as in **Preview** (or scrolls to the paragraph when the match is hidden, such as a link address). HTML in Markdown with `<` or `>` inside quotes also shows right.
- **Typed signatures keep one letter height and the whole last letter.** Typed signatures now use the same letter height regardless of name length (keeping any size you set by hand) and no longer cut off the last letter; create earlier typed signatures again to update them.
- **Bookmarks files switch cleanly and lists stay intact.** Changing the **Bookmarks file** in Settings copies your bookmarks and note folders over (or uses an existing file as it is) and updates open PDFs at once. One damaged entry no longer makes your list of bookmarks, note folders, or signatures look empty.
- **Photos keep details, follow the text setting, and take several web drops.** Saving an edited JPEG or PNG keeps its captions, comments, and print size, and **Remove Location Info** is more thorough. A photo in **Markup** is read for text only when **Recognize text in scanned pages** is on (**Find** outside Markup still reads it), marks added while **Share** prepares a copy are included, and dropping several web pictures at once brings all of them in order.
- **Typing in another tab and page changes stay safe.** While you are still typing in another tab or window of the same PDF, **Print**, **Export**, **Copy Pages**, and dragging the title or pages out tell you to finish there first, while **Combine Files** brings those words along, and **Print** waits for a recent **Undo** or **Redo**. Pressing **Undo** or **Redo** while pages change remembers one press and carries it out once the pages are ready.
- **Close Other Tabs asks about one tab at a time.** When several other tabs need an answer before closing, Cove asks about them one by one.

**Settings > What's New** in Cove has the whole list. To update, close Cove and install this version over the old one. Your settings stay.

### Install it

1. Download **Cove.Setup.exe** below and open it.
2. Windows does not know the program yet, because it has no paid signature. If it says **Windows protected your PC**, choose **More info**, then **Run anyway**.
3. Choose **Install**. Cove needs no administrator. Windows' **Settings > Apps > Installed apps** (**Apps & features** on Windows 10) removes it. Your settings, signatures and earlier versions of edited files stay; the [README](https://github.com/AOE-234/cove-windows#privacy) says how to delete them.

### Tell us how it goes

[Open an issue](https://github.com/AOE-234/cove-windows/issues/new) for anything that goes wrong. Say what you did, what happened, and which Windows and PC you have. Please do not attach a file that holds other people's names or work. [Known limits](https://github.com/AOE-234/cove-windows#known-limits) lists what we know already.

### Check the download

In PowerShell, `Get-FileHash Cove.Setup.exe` shows a long number. Capitals aside, it should be the one in **SHA256SUMS.txt**. GitHub built this very file from the public source and signed a record of that: `gh attestation verify Cove.Setup.exe --repo AOE-234/cove-windows` checks it.

The [source](https://github.com/AOE-234/cove-windows) is public, under the AGPL 3.0 or later. **Licenses.txt** has the licenses of everything built in.
