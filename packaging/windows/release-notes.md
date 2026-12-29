**A test version (beta) of Cove for Windows.** It opens PDFs, photos, SVG drawings and Markdown on 64-bit Windows 10 and 11, and lets you mark them up. For the Mac app, see the [latest release](https://github.com/AOE-234/cove/releases/latest).

It passes its tests on GitHub's machines, which run Windows Server 2022 and 2025. We have not tried it on Windows 10 or 11 itself, and know of nobody who has used it on a PC of their own yet. **Keep a copy of every file that matters while you try it.**

Changes to a PDF, and turning, cropping or color changes to most photos, are saved by themselves into the file you opened. **File > Revert To** brings back earlier versions. Save Markdown with **Ctrl+S**. Markup on a photo or an SVG is kept only if you export or save a copy.

How fast it is on Windows is not proven: there are only single measurements, from machines without a graphics card. Tell us how it feels on yours.

### Used an earlier version?

Install this version soon: it closes security faults when opening damaged or purposely harmful PDFs, drawings, and photos (no one has reported this happening). If you used beta 5 (0.14.33) or older, check these files:

- **Password-protected PDFs exported in Cove:** Export them again from the original with a password in this version and replace the old files (re-saving does not help, and sent copies stay weak, though passwords were never given away). Files locked by other apps are not affected.
- **Redacted PDFs you shared or kept:** Redact them again from the original and replace or re-share the old copies; earlier versions could leave markup, form answers, screen-reader text, off-screen pages, letters beside a mark, or words in background patterns, see-through masks, or text shown as blank space.
- **Any chosen pages taken from a private PDF:** If you exported, dragged, copied, or moved pages from a PDF with private pages, make the copy again from the original and replace or re-share it; earlier versions could carry unseen images from other pages (exporting pages as pictures was not affected).
- **PDFs where you deleted private pages:** Delete those pages again from the original and replace or re-share the copy, because in some PDFs pictures from deleted pages could remain in the file (opening and saving in this version does not clean an old copy).
- **Clean copies you shared or kept:** Make them again from the original, because earlier versions could still hold words from a removed note where nobody sees them.
- **Flattened copies:** Compare earlier copies with the original and export again if any picture, word, or answer is missing or wrong, or if hidden notes appeared.
- **Forms filled in or graded side by side in Split View:** Check those fields for missing or wrong entries.

### New since beta 5

- **Safer opening and stronger redaction.** Closes security faults when opening PDFs, drawings, and photos. Redaction removes covered text in see-through masks, text shown as blank space, and most repeating background patterns, leaves no leftover letters beside a mark, checks the saved file, and runs across multiple pages only when every chosen page is ready.
- **Forms in Split View open on the first click.** Clicking a text field or drop-down on the inactive side opens it right away instead of ignoring typing or letting **Tab** overwrite another field. Split View also warns if the inactive file cannot be saved.
- **Page commands act on the page in front of you.** Returning to a tab left on a later page no longer runs Rotate or Delete on that hidden page while showing page 1.
- **Form answers with symbols and international names show up.** Fields and drop-downs display ✓, ≤, α × β, CO₂, Ł, and Chinese or Japanese names, and **Export Flattened Copy** matches what Cove shows while keeping page pictures, words, and hidden layers intact.
- **Deleted pages, chosen pages, and clean copies leave less behind.** Saving after deleting a page cleans out its own pictures, form answers, and screen-reader text; exported, copied, or dragged pages carry only their own images; **Export Clean Copy** removes hidden words from stripped notes and is also in **Page Tools**.
- **Damaged and password-protected PDFs keep your work.** Slightly damaged PDFs keep your newest pages and marks or tell you when they cannot save, and password-protected PDFs keep every page when opened and saved.
- **Tools, Undo, and shortcuts stay where you are working.** Bringing Cove forward with the Pen leaves no dot, **Ctrl+1** to **8** and the Split View shortcut no longer leave Cove ignoring marks, **Ctrl+Z** stays in Find and other text fields, **Space** stays in text fields, and **Delete** with a menu open leaves selected page marks alone.
- **Closing, printing, and exporting wait for your work.** Cove finishes exports, renames, and items still being added before closing or quitting, and prompts about marks drawn on a photo or SVG drawing while a window is closing.
- **Paste files from File Explorer with choices.** Copy files in File Explorer and press **Ctrl+V** to open them in tabs, windows, or Split View, add them to the open PDF, combine them, or paste a picture onto the page or photo. For a copied photo, **Paste** is in the menu too.
- **Dragged pages copy unless you hold Shift.** Dragging pages to another Cove window copies them; hold **Shift** when you drop to move them.
- **Large pages export as pictures.** Pages such as 11 × 17 inches no longer stop an export at 600 dpi, and Cove names any page that is too large.
- **Notes show more and keep your typing safe.** Numbered checklists, HTML boxes and pictures, text after dividers, and more accurate formulas show properly (deeply nested formulas show their source); printing and exporting wait for local pictures and tables; typing stays safe during outside-change prompts, and unsavable notes offer a copy in another folder.
- **Photos keep details, Photoshop layers, and other photos' edits.** Edited photos keep color profiles, dates, cameras, and captions or ask to export a copy; Photoshop-layered TIFFs stay untouched; closing one unsavable photo keeps edits to other open photos; and more SVGs, TIFFs, animated WebPs, and `.jpe`/`.jfif` files open properly.
- **Safer renames, dates, and startup.** Leaving out `.md`, `.jpg`, or `.svg` in **Rename** adds the ending back, PDFs or photos dated before 1601 no longer close Cove in Inspector, opening a file as Cove quits works far more often, Setup warns if an older Cove is still open, and temporary sharing copies are removed after a day.
- **Less repeated work behind the scenes.** Repeat PDF searches rescan only changed pages, blank scans are checked once, background tabs stop drawing pages ahead until shown, and Sharpen does less work for the same image.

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
