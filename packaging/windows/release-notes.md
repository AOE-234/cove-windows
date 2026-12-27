**A test version (beta) of Cove for Windows.** It opens PDFs, photos, SVG drawings and Markdown on 64-bit Windows 10 and 11, and lets you mark them up. For the Mac app, see the [latest release](https://github.com/AOE-234/cove/releases/latest).

It passes its tests on GitHub's machines, which run Windows Server 2022 and 2025. We have not tried it on Windows 10 or 11 itself, and know of nobody who has used it on a PC of their own yet. **Keep a copy of every file that matters while you try it.**

Changes to a PDF, and turning, cropping or color changes to most photos, are saved by themselves into the file you opened. **File > Revert To** brings back earlier versions. Save Markdown with **Ctrl+S**. Markup on a photo or an SVG is kept only if you export or save a copy.

How fast it is on Windows is not proven: there are only single measurements, from machines without a graphics card. Tell us how it feels on yours.

### New since beta 4

- Opening Settings with **Ctrl+comma** and closing it no longer leaves the pointer stuck as a hand in PDFs, photos, SVG drawings or Markdown, where every drag moved the page and Pen and Highlight left no mark until you pressed Ctrl again.
- In a narrow window, clicking beside the photo strip or a note's Contents or Search Results now only closes it instead of drawing, moving the picture or following a link. **Escape** closes the photo strip.
- In Split View, your first drag over words on the other page now selects them at once in PDFs and Markdown, and brings that page into use when you let go.
- While editing Markdown in Split, the button beside Preview now turns only that note's split sideways or upright instead of opening Split View, and is hidden when the window is too narrow.
- In a PDF's More menu (**⋯**), **Hand** and **Cursor** under **Page Layout** now work, and **Hide Sidebar** is offered only while a sidebar is showing.
- Damaged PDFs are safer to open.

**Coming from beta 3 or older?** If you redacted a PDF with a version before beta 4, redact the original again before you share it, since form answers, notes, stamps, links and pen marks under a redaction could stay in the file.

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
