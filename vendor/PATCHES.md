# What Cove changed in the libraries kept here

Each folder is a crate from crates.io, wired in with `[patch.crates-io]` in the
root `Cargo.toml`. What only other systems need has been taken out. `iced_graphics`
and `iced_widget` are kept in the interface library, with notes of their own.
Compare each with its release before taking a newer one, and drop a copy once the
release does what the change was for.

## mupdf-sys 0.8.0 (MuPDF 1.27.2)

Archive SHA-256 `1c20755e9694e43da4ce8ee2e0211d63883cccd68d314ea4d518c031efee7d8e`.
AGPL-3.0; MuPDF's licence is in `mupdf/COPYING`. Paths below are in
`mupdf/source` unless they say otherwise.

### Building, and what is left out

`build.rs` alone compiles the C, for `x86_64-pc-windows-gnullvm`, without `make`. Its
`FEATURES` switch off what Cove never opens or writes. The files for those, for other
systems and for other processors are gone, and so is every branch of the rest that the
compiler never enters: more than half of the release's lines. After bringing in a newer
MuPDF, build once, run the two scripts, and build again. The `.o` files must come out
the same, byte for byte, and `bindings.rs` but for its comments:

- `scripts/windows-only-c.py` cuts the branches for other systems by their names.
- `scripts/unread-c.py` asks the compiler which branches it enters and cuts the rest.
  It wants the list of compile commands, which a stand-in for the compiler can write.

Files whose functions neither the Rust side nor another file asks for, by `llvm-nm`, are
gone as well, such as e-books, Office files, barcodes and font subsetting,
and then the headers no compile reads, by `clang -M`. The other `.o` files stay the same.

### Fonts and colours

- `fitz/font.c`, with `prev_windows::fonts` through `mupdf/src/system_font.rs`,
  finds the fonts Windows has by name, for text whose font a PDF only names and for
  marks and formulas the usual fonts lack. No font of Windows goes with Cove.
  `load_fallback_font` has no Chinese, Japanese or Korean list on purpose: what it
  finds is copied whole into the file with a styled text box, about 20 MB. Run
  `cargo test -p prev-pdf --test pdf_editing asian`.
- `wrapper/font.c` and `mupdf/src/font.rs` show the editor the same lookup, so it
  can warn before it saves a character nobody can draw.
- `fitz/color-lcms.c` and `fitz/colorspace.c` draw a page in the display's own
  colours, from its profile, through LittleCMS.
- `wrapper/image.c` reads and writes a picture's one-bit fields. Windows starts them
  at a different place, which bindgen gets wrong, so the bindings' own
  `use_colorkey`, `interpolate` and `scalable` must not be used.

- `mupdf/src/system_font.rs` holds each font file once. Every use of a font had its own
  copy of the whole file. What no font or PDF needs any more goes when a PDF is closed
  or another font is read, except for the last 64 MB. A font that is missing is asked
  for again after a minute, as it may be added. `Arial,Bold` and the name of a subset
  (`ABCDEF+TimesNewRoman`) find the face. `buffer.c` never moves the bytes of a buffer
  that is `fixed`, as fonts on other threads read them. Each use still gets a font of its
  own, as MuPDF writes the style that was asked for into it. `html-font.c` keeps a font
  together with whether small capitals were asked for. (`mupdf_windows_fonts.rs`.)

### One mark's picture must not show on another

In `mupdf/source/pdf/pdf-annot.c`, `pdf_set_annot_appearance` gives an annotation
an `AP` dictionary of its own and always puts a new picture in. Fields of several
pages can share the dictionary, and pages inserted since the file was opened share
their pictures: a grade typed on one page showed on the others. A whole save leaves
the old pictures out. The dictionary of a checkbox's states inside it is copied the
same way. Tests: `a_grade_shows_on_its_page_alone_though_two_boxes_share_a_picture`,
`a_new_picture_for_one_checkbox_leaves_its_twin_alone`.

### Redacted words must not stay in the tags

A tagged PDF repeats its words outside the page, for screen readers. When a redaction or
a text edit removes letters, the filter in `pdf-op-filter.c` also removes what the tags
say in their place (`ActualText`, `Alt`, `E` and `T`), in the content and in the structure
tree above it. Upstream wrote the edited `ActualText` over `Alt`, and left both in place
when the letters did not match. `removed` in `pdf_sanitize_filter_options` counts what was
taken out, so a picture or form inside a tag clears it too. `pdf_filter_xobject_instance`
in `pdf-clean.c` starts its pointers at NULL, since a failure drops them. Test:
`redacted_words_are_gone_from_every_tag_of_the_saved_file` reads the saved file's own bytes.

### One document must not meet another's

In `mupdf/source/pdf/pdf-xref.c`, `pdf_drop_document_imp` used to call
`pdf_empty_store(ctx, doc)` at upstream line 2007. It now makes that call
immediately after `fz_defer_reap_start`, while this document's resources
and object table are still valid. The existing store lock protects removal
of the closing document's keys and concurrent lookups. Other documents
keep their entries.

In `mupdf/source/fitz/store.c`, `fz_find_item` (upstream line 625) and
`fz_store_item`'s duplicate-entry path (line 512) now read the cached
value into a local variable under the store lock. Both retain the value
before unlocking. Only the value is retained, so the return must use
the local variable.

In `mupdf/source/pdf/pdf-store.c`, `pdf_cmp_key` checks the two keys'
owning documents before comparing their contents. This prevents lookups
from consulting another document's changing object table during edits,
full saves or repairs. The indirect-object hash already includes its owner.
In `fitz/store.c` the two linear scans check the stored key type before
calling its comparator. The fallback font uses the same value destructor
as PDF fonts but has its own key representation.

`crates/prev-pdf/tests/mupdf_cache_ownership.rs` checks the `pdf_cmp_key` change
directly and fails at once when an upgrade drops it.

A redaction or a text edit that removes letters also removes what the page's tags
say in their place (`ActualText`, `Alt`, `E`, `T`), in the page and in the structure
tree above it (`pdf-op-filter.c`). `removed` in `pdf_filter_options` counts what was
taken out. `tests/pdf_editing/tagged_redaction.rs` reads the saved file's own bytes.
`pdf_filter_xobject_instance` in `pdf-clean.c` starts its pointers at NULL, since a
failure drops them.

### Pictures

The local image filter in `pdf-op-filter.c` preserves the sampling flag on
a replacement's soft mask as well as its color image. `wrapper/image.c`
wraps owned color and coverage samples as PDF-style image buffers. This lets
the screen and the saved copy use the same tile decoder at small sizes.

Save Enhanced Copy opts into an image-only filter in `pdf-op-filter.c`
and `pdf-clean.c`. The normal sanitizer can round text and transform
coordinates across pixel boundaries. The image filter uses the MuPDF lexer
to pair each original image or form invocation with its private replacement.
It keeps the surrounding instructions verbatim when every invocation agrees.
Inline images, mismatches and streams larger than 16 MiB keep the sanitizer
output. Forms can inherit page resources. A Type 3 font that inherits its
images keeps the original names for its glyphs. Ordinary saves and redaction
use their existing paths. Run `cargo test -p prev-pdf --lib sharpen` to check
shared images, inherited resources, inline data and coordinate precision.

Sharpen also replaces stencils and the images inside soft mask groups.
`mask_group` in `pdf/interpret.h` asks the image filter to visit those groups:
it gives each use of one its own copy, runs the same filter over it, and
reports when it goes in and out. Without the callback groups stay untouched.
`mupdf_deflate`, `mupdf_new_packed_image` and `mupdf_new_stencil` in
`wrapper/image.c` hold a restored picture compressed once, so the screen and a
saved copy read the very same samples. `mupdf_repack_image` packs those tighter
for the file. `ImageUse` in `mupdf/src/pdf/filter.rs`
tells pictures, stencils and mask images apart. The tests are in
`crates/prev-pdf/src/sharpen/tests/coverage.rs`.

Both raster paths in `mupdf/source/fitz/draw-glyph.c` identify Type 3 fonts
by the prepared glyph lists they draw. The source programs go away when
the PDF closes. The lists live as long as the font, including in detached
previews. `sharpen_detached_copy_keeps_type3_text_above_the_picture` checks
that a new preview can still draw previously uncached glyphs.

When a pattern fits within one cell, `pdf-op-run.c` paints the cell
directly. `FZ_DEVFLAG_PATTERN_CONTENT` in `fitz/device.h` marks this range
through `list-device.c` and the Rust device wrapper. It has no drawing
effect. This keeps pattern artwork out of the list of replaceable images
even when a clipped icon shares its image with a figure. Exercise both
paths with `sharpen_with_a_clipped_pattern_keeps_the_icon_and_other_use_intact`.

### Security fixes from later MuPDF versions

These faults are in 1.27.2. Drop these changes when moving to a version of
MuPDF that has its own.

- CVE-2026-3308: a picture that claims an extreme width made the room for one
  unpacked row far too small, and unpacking wrote past it.
  `fitz/draw-unpack.c` measures rows in `size_t`, refuses impossible sizes in
  `fz_unpack_stream`, and checks each sum before asking for memory.
  `pdf/pdf-image.c` multiplies a picture's size with a check at every step,
  and refuses an inline picture over 2 GB, which its reader cannot count.
- CVE-2026-7233: `index_load` in `fitz/subset-cff.c` compared the end of a
  font table with the font's length but left out where the table starts, so a
  cut-off font was read past its end. Where upstream allows a table that ends
  exactly where its data should start, this copy refuses it, because the last
  offset would already be read one byte too far.

Four later fixes for damaged or hostile files are here too. The names in
brackets are upstream's.

- Shading background (bug 709239, `bf0c4e65`): `fz_draw_fill_shade` in
  `fitz/draw-device.c` filled the whole clip area, though a half-clear blend
  draws into a layer only as big as the blend. All four loops now stay inside
  `bbox`.
- Colored letters (`616734fa`): `fitz/draw-glyph.c` kept one copy of a colored
  Type 3 letter for every colorspace, and a group with fewer samples a pixel
  was written past its end. The key now holds the colorspace itself, which the
  kept letter keeps alive. Only Type 3 letters need this here; a letter with
  outlines is a mask and still shares one copy.
- JPEG profiles (bug 709561, `88047647`): `fitz/load-jpeg.c` refuses a photo
  whose color profile disagrees with its number of samples a pixel.
- Deep nesting (`5ecaa8a0`): `pdf_cycle` in `pdf/pdf-object.c` stops after 256
  levels, direct objects included, because each level is a call of its own.
  `pdf_walked_before` in `pdf/pdf-page.c` marks visited objects as bits, so a
  deep page tree still opens and takes time in proportion to its depth.
- The inline picture limit in the first item above covers the length that
  `pdf_open_inline_stream` takes as an `int`.

`crates/prev-pdf/tests/mupdf_damaged_sizes.rs` checks all of these but the one in
`fitz/subset-cff.c`. MuPDF's own way there, `pdf_subset_fonts`, is not in this copy: Cove
cuts only two of Windows' own fonts to size (`grading_font` in `fitz/font.c`), never a
font out of a PDF.

### Files made to hang or crash the reader

Found by reading MuPDF 1.27.2, not from an upstream fix. Each change carries a
`Cove:` comment.

- `pdf/pdf-page.c`: a page number that starts near the largest `int` wrapped
  around, and its letters were written far outside their buffer when the file
  opened. Numbers are counted in `int64_t` and stop at `INT_MAX`; past 100,000
  letters and Roman numerals become digits. A label tree that holds itself is
  read once.
- `pdf/pdf-appearance.c`: a squiggly line with no height, a cloudy border with
  no size and a comb field for two billion letters each drew for ever or until
  memory ran out. Each now has a smallest step or a largest count. A cloudy
  side also starts afresh when a longer one before it left more than one step
  over; without that a short side after a very long one drew almost for ever.
- `pdf/pdf-function.c`: `mix_samples` leaves out the inputs whose value is on a
  sample. The work doubled with every input.
- `pdf/pdf-form.c`: walks up and down a form's fields end when a field is its
  own ancestor or child. `fitz/outline.c` and `pdf/pdf-outline.c` follow
  bookmarks 256 levels deep; the Rust wrapper keeps 128.
- `pdf_bake_annot` in `pdf/pdf-form.c` named a mark's picture after its object
  number. Marks written into `Annots` itself have none, so when flattened each
  was drawn as the last one. It now takes the next free name.

`crates/prev-pdf/tests/mupdf_endless.rs` checks these. The threads in
`crates/prev-pdf/src/worker.rs` have 16 MB stacks for the levels that remain.

### Pictures in notes, round line ends and shared tables

Found by reading MuPDF 1.27.2, not from an upstream fix. Each change carries a
`Cove:` comment. Shared values use the `__atomic` functions, which work on every
system.

- `html/html-parse.c`: a picture inside a text note (`/RC`) is decoded as its
  page opens, and its bytes, not its label, chose the reader. Only JPEG, PNG
  and GIF are read now. TIFF, PNM, BMP and the rest gave a hostile file four
  ways to read or write outside its memory.
- Those four sums are also right at the source, for pictures from elsewhere:
  `fitz/load-tiff.c` (a row with its colors written out, and a tile),
  `fitz/load-png.c` (rows and interlace passes in `size_t`, and room for a
  fourth clear color) and `fitz/load-pnm.c` (packed dots move on once a row).
- `fitz/draw-path.c`: a round line end (`do_linecap`) takes thousands of steps
  at most. A huge line width asked for billions. Round corners (`fz_add_arc`)
  had no such limit until 27 Dec 2026: this note said they did, and the test
  wrote its width as `1e30`, which is not a number in a PDF.
- `fitz/subset-ttf.c`: the search for a letter's name read one entry past the
  table while saving superscripts.
- `fitz/font.c`, `fitz/draw-unpack.c`, `fitz/crypt-aes.c`: another thread sees
  a shared font or table only when it is complete. Two threads may both make
  one; the first font is kept and the other let go.
- `fitz/stream-open.c`: a jump of more than 2 GB inside a PDF held in memory is no longer
  cut to 32 bits, which read outside the file and closed Cove
  (`crates/prev-pdf/tests/mupdf_far_seek.rs`).
- `fitz/stream-read.c`: skipping ahead no longer copies into one buffer that
  all threads share. `fitz/buffer.c`: a buffer of one byte can grow.

`crates/prev-pdf/tests/mupdf_note_pictures.rs` checks these, apart from the
table lookup, the first use of the two tables and the skipping.

### Small corrections to MuPDF's own slips

- `pdf-object.c`: looking up the last name of a sorted dictionary (over a
  hundred entries) said it was missing, and saving wrote it twice.
  `pdf_obj_refs` reads the count as the threads change it, and
  `pdf_drop_array` frees an array as an array.
- `pdf-op-run.c`: a drawn letter's outline pattern was looked up with an
  index that belonged to the page around it.
- `pdf-op-filter.c`: a picture that an image filter leaves alone comes back
  kept, and is now dropped here as an inline one is. Redaction leaked every
  picture it did not touch. The Rust filter in `vendor/mupdf/src/pdf/filter.rs`
  keeps every unchanged picture to match; change both together. The checks
  for a changed fill or stroke color compare the values already written.

`crates/prev-pdf/tests/mupdf_upkeep.rs` checks these.

### What a redaction leaves behind (27 Dec 2026)

Found by reading MuPDF 1.27.2, not from an upstream fix. Each change carries a
`Cove:` comment.

- `pdf-clean.c`: `rect_touches_redactions` looks at every mark. It stopped at
  the first that touched a drawing, so one wholly under a later mark stayed.
  A form that is redacted loses its `PieceInfo` and `Metadata`; `is_redaction`
  tells that apart from Sharpen, which uses the same function.
  `pdf_redacted_pixels` puts the ends of a mark in order: a very tall mark over
  a soft mask came back reversed, and clearing it wrote far outside the mask.
- `pdf-op-filter.c`:
  - `pdf_match_tag_text` stops at the end of a tag's text. A letter table that
    gives 0 for a letter matched the zero byte after it and moved memory beyond.
  - A removed drawing counts as removed, so its tags lose their words too.
  - When the shape removed also crops, the crop is empty from then on. It used
    to pass to the next shape, and what it had hidden came into view. Words
    left out for that reason are taken from their tags (`clipped_away`).
  - A new color space is followed by its color even when the numbers are the
    same. `set_default_cs_values` goes by the kind of space, not its name on
    the page, which it never knew.
  - A tag whose parent is missing no longer stops the redaction partway.
  - What a form lacks in its own list it takes from those around it, as when it
    is drawn: `pdf_filter_xobject_instance` gets the whole stack of lists. A
    form without a list was read with the new one, which holds only what the
    page used so far, and no form saw the page's. Letters were measured wrong,
    so part of a marked word stayed, and pictures and fonts were lost.
  - `copy_resource` takes a name with `/` in it as one name, not as a path.
- `pdf-op-buffer.c`, a picture written in the page's text (`BI`):
  - One with a color space of its own is written as RGB dots. It was written
    with an empty name, and no program could read it. `pdf-interpret.c` knows
    the name of a color space under its long key too, and `pdf-op-filter.c`
    drops the name when the picture's colors have changed.
  - A one-color picture that a mark covers in part is written with one bit a
    dot, not eight. `/ColorTransform` goes with the second of two filters.
- `pdf-clean.c`: a picture covered in part stays smooth (`/Interpolate`). One
  in a spot color is written in the colors behind it, and a Lab one in RGB.
  The first stopped the redaction halfway, the second lost its colors.
- `fitz/printf.c`: `%n` escapes all that ends a name, such as `(` and `%`.
- What cannot be read (`PDF_PROCESSOR_REQUIRES_ALL_CONTENT` in `interpret.h`):
  - A page that is written anew stops with an error at a picture that cannot be
    read, or after 100 unknown words. Both went from the saved page without a
    word. `pdf_check_page_is_read` finds out before anything has changed.
  - A page that is drawn leaves out only that picture. A scan with a damaged
    shared part ended the page, or kept it from showing at all.

`redaction_leftovers.rs`, `beside_redactions.rs` and `unread_pictures.rs` in
`crates/prev-pdf/tests/pdf_editing/` check saved files, and `mupdf_hostile.rs` the two small functions on their own. Never run the old
code on such files: it writes outside its memory.

### Pages, copies and saves of odd files (27 Dec 2026)

Found by reading MuPDF 1.27.2, not from an upstream fix. Each change carries a
`Cove:` comment.

- `pdf-page.c`:
  - A page taken out keeps the size, turn and fonts its group gave it, and a
    page put into a group takes none of that group's. A page moved between
    groups came out in the wrong size, with other letters.
  - Page counts, page labels and page groups are followed once. A group that
    was its own parent, or a branch listed twice on every level, never ended.
  - `pdf_add_page` drops its page once when no object number is left. It was
    dropped twice: never run the old code on such a file.
- `pdf-form.c`:
  - `pdf_bake_document` passes an error on. It hid it, and "flat" copies still
    had live marks. A list of pictures the file lacks is made anew.
  - A baked page gets its own `Contents` list. A shared one showed the marks on
    the other page too.
  - `mark_field_dirty` visits a field once.
- `pdf-crypt.c`: `pdf_encrypted_len` is 0 for an empty stream, for which
  `pdf_encrypt_data` writes nothing. It said 32 with AES, and the next objects
  were read as that stream.
- `pdf-graft.c`: copies from a list of what is left, not by recursion, which
  stopped after about 120 bookmarks in a row.
- `pdf-object.c`: a space follows an empty name, which otherwise took the value
  after it as its name.
- `pdf-write.c`:
  - The hex filter comes off a copy of a filter list. Streams that shared the
    list could not be read once the first was written.
  - An object that cannot be read is left out of a full save when nothing leads
    to it (`object_in_use`). One in use still stops the save.
  - `renumberobj` sorts a dictionary of more than 100 entries before it walks
    it. The first entry put back sorted it on the way, so one name was given a
    new number twice and another none.
  - `pdf_write_document` knows of bytes before the PDF header, as
    `pdf_save_document` did, so a signed file with some can be added to.
- `pdf-xref.c`: a table whose entries take no bytes is refused, and so is
  another table once those read have 33 million entries together
  (`pdf_xref_has_room`). MuPDF then rebuilds the table from the file. It does
  not once there are unsaved changes (`keep_unsaved_changes`), which it would
  lose: the object stays unreadable, and `pdf-write.c` decides as above.
- `wrapper/pdf_document.c` has `mupdf_pdf_reload_layers`, for pages added with
  layers of their own.

`crates/prev-pdf/tests/pdf_editing/page_groups.rs` and `odd_files.rs` check
saved files; `mupdf_hostile.rs` has those that never ended, with a time limit.

### Odd marks (27 Dec 2026)

Found by reading MuPDF 1.27.2, not from an upstream fix. Each change carries a
`Cove:` comment.

- `pdf-annot.c`: a text box gets a new callout line only when it has one and
  moves. The line is turned back from the page to the file the right way around,
  and keeps its bend. The arrow used to jump on a turned or cropped page. An
  inset wider than the box no longer makes the search for its edge endless.
- `pdf-appearance.c`: a tick box whose `/AS` is no name counts as off. It
  stopped its whole page from opening. The limits on cloudy and squiggly lines
  hold for the whole mark: 40,000 clouds, 100,000 steps. They were per side.
- `vendor/mupdf`: `PdfObject::as_string`, `readable_contents` and
  `readable_author` give a text as far as it can be read. One letter that could
  not be read made all the words look missing.
- `pdf-form.c`: a mark drawn into its page (`pdf_bake_annot`) stays on its layer.
  A flat copy showed what a layer that is off had hidden. The layer goes around
  the drawing, not on it, as marks can share one. `shared_ap.rs` checks it.
- `pdf-form.c`: a page whose marks are drawn into it gets a copy of the fonts and
  pictures listed in the page tree, as in `pdf-page.c`, and of a layer written in
  the mark itself, unless they have a number. What had two holders was renumbered
  twice when the copy was written, so the page lost what it showed, or showed a
  mark whose layer is off. `shared_ap.rs` checks it.

`crates/prev-pdf/tests/pdf_editing/odd_marks.rs` checks saved files, and
`mupdf_endless.rs` how much is drawn.

### Answers in form fields (27 Dec 2026)

Each change is in `pdf/pdf-appearance.c` and carries a `Cove:` comment.
`crates/prev-pdf/tests/pdf_forms/form_fields.rs` checks saved files.

- An answer with a letter outside the form's own fonts (✓, →, ₂, ő), or in a
  field with a default style (`/DS`), is laid out as a story. For one line that
  gave no size where the form says automatic, and started too low where it
  names one: the answer was blank or cut. `write_rich_content` now lays the line
  out once to measure it, then again as large as the box holds, in the middle.
  A set size only shrinks when the letters are higher than the box. A line no
  longer wraps out of sight. Text boxes without a size get 12, as their ordinary
  letters do.
- `write_rich_comb` puts such letters into the cells of a comb.
- `text_needs_rich_layout` also sees letters that `write_string` would replace
  by a dot, as in "≤ 5".
- A field nobody changed keeps its picture when no font here has all its letters.
  It counts as drawn then, so that the next update leaves it alone.
- `choice_word`: a drop-down of a form that asks for its pictures
  (`/NeedAppearances`) showed the code of its answer, as "2" for "Fat". It shows
  the entry's word now, and `forms.rs` no longer puts the word in for a moment.
- `language_with_letters`: a Chinese name in a form of another language got the
  Japanese font, which lacks many of its letters, and they were not drawn. Such
  an answer now takes the simplified Chinese font as a whole, or the Japanese one
  if only that has all its letters (𠮷). An answer the form's own language can draw
  keeps its font.
- `pdf-annot.c`: without a language, the font a field names tells it. The test was
  the wrong way round, so every font meant simplified Chinese. One that names no
  Japanese, Korean or traditional Chinese font still does. A line's caption
  goes through `language_with_letters` too now.
- `pdf_append_utf16`: a letter beyond the first 65,536 (𠮷 in a name) went out as
  five digits and garbled the rest of its line, here and in `pdf-device.c`. The
  latter also places letters by the full width that a reader gives them there.
- `struct text_ahead`: every line of a long text read all that was left of it, for
  its length and its first script. Both are kept from line to line now; what is
  drawn is the same (`mupdf_endless.rs`).

### Forms that draw themselves (27 Dec 2026)

`pdf-clean.c` tells the sanitize and picture filters which forms their content
is inside of (`form_ancestors`, set by `pdf_set_filter_caller`). Only the
picture filter knew, so a redaction on a page with a form that draws itself went
round until it failed, with the page half changed. Now a redaction leaves out
the inner call, which draws nothing anyway, and any other filter keeps the form
as it was. `mupdf_hostile.rs` checks it.

### Pictures larger than their room (27 Dec 2026)

Each change carries a `Cove:` comment.

- `thirdparty/openjpeg/src/lib/openjp2/j2k.c` wrote past the end of its list of
  tile-parts when a picture lists them up front (TLM) but has more, without
  saying how many (`bug_jpx.pdf` of pdf.js). This is a fault in OpenJPEG itself.
  The list is now built again then.
- `fitz/load-tiff.c`: `tiff_check_size` runs again once the kind of picture has
  set the bits per sample. Two kinds raise them to 8, and the row was then far
  shorter than what was read from it.
- Cove's photo reader hands MuPDF only bytes that begin like JPEG 2000
  (`crates/prev-image/src/decode.rs`). A TIFF or PSD named `.jp2` got through.

`crates/prev-pdf/tests/mupdf_note_pictures.rs` checks the first two. Never draw
such files with the old code: it reads and writes outside its memory.

### Drawings that never ended or lost their place (27 Dec 2026)

Found by reading MuPDF 1.27.2, not from an upstream fix. Each change carries a
`Cove:` comment.

- `pdf-op-run.c`:
  - `end_softmask` clears the caller's `softmask_cs` with the rest. When the
    page failed after that, the mask's color space was given back twice, and
    the shared RGB space could be freed while in use.
  - A letter drawn by the page (`d0`) finds the state of its shading in its own
    list, as it does for a pattern. The index was the page's, so the shading was
    in the wrong place and could be read from past the end of the list.
  - `softmask_tr` stays in the state. The first shape under a mask took its
    transfer function away from the next.
- `pdf-pattern.c`: a pattern with no step, or a step of 0, moves by the size of
  its cell. `draw-device.c`: when over four million copies are left after
  `tile_skip`, `whole_steps_in_a_pixel` puts them a pixel apart, which still
  covers every pixel. A see-through pattern of that kind can be slightly lighter.
  Where many cells lie over each other, `pdf-op-run.c` first finds out which part
  of a cell its marks can reach, and `draw-device.c` paints only what can be seen: no
  empty rows and columns of a cell, and no copy of a solid one that a later copy
  covers. An overlapping cell of over 2 GB is left out, as in MuPDF.
  Where that is still over 2^30 pixels, the copies beside each other are put together
  first, and then the rows of them (`put_rows_together`), which gives the same picture.
  Cells with see-through pixels, which it rounds in another way, are painted so from
  2^32 pixels on. A turned pattern cannot be: past that it is left out, and the page
  goes on.
- `draw-device.c`: large letters look up their state again after each one drawn
  as a path. That can enlarge the stack of clips, which frees the old one.
- `draw-path.c`:
  - Every dash is placed by its distance from the start of the line, and whole
    patterns out of view are passed over at once. A far end left nothing of the
    line, or counted dashes for ever. Lengths along the line are `double`.
  - A line is drawn solid when the area in view is over 100,000 times as long
    as its pattern of dashes, as it is for one as wide as a number can be.
  - `fz_add_arc` has the limit on steps that `do_linecap` has.
- `draw-edge.c`: the list of edges in a row grows by half its length. It grew by
  64 entries, and Windows copies such a list each time where macOS makes it
  longer in place, so a row with millions of edges never ended.

`crates/prev-pdf/tests/mupdf_drawing_limits.rs`, `mupdf_upkeep.rs` and
`mupdf_note_pictures.rs` check these. Never run on the old code: the very wide
dashed line, the tall pattern without a step (both fill memory) and the large
letters under many clips (read freed memory). The last was not seen to fail
before the change, since that needs AddressSanitizer.

### Limits on colors, notes, forms and tags (27 Dec 2026)

Found by reading MuPDF 1.27.2, not from an upstream fix. Each change carries a
`Cove:` comment.

- `pdf-function.c`: an entry of a color table stays inside it. A `float` cannot
  hold every size over 16 million, and the last entry was read from past the end.
  Of the inputs that lie between two entries, the first 16 are mixed exactly and
  the rest take the nearer entry; each one doubled the work. `true` and `false`
  in a calculator function are put on its stack.
- `html-parse.c`: `<col span>` stops at 1,000, like `rowspan` and `colspan`.
- `css-apply.c`: a style in a note gets its fonts by name, never from a file it names.
  `mupdf_note_fonts.rs` checks this.
- `pdf-op-run.c`:
  - Tags nested more than 1,000 deep are ignored, as broken ones are. The words
    and the drawing stay.
- `draw-device.c`:
  - A pattern cell kept from another place is moved to its own (`pixmap_at`), or
    drawn again when it covers a pixel more or less there.
  - The background of a see-through shading is faded once, not twice.
  - A mask inside another keeps the outer one's way of converting colors.
  - Outlined and clipping letters left of the page or above it round like filled
    ones. They were a pixel off.

`mupdf_drawing_limits.rs`, `mupdf_upkeep.rs` and `mupdf_note_columns.rs` in
`crates/prev-pdf/tests` check these. On the old code, use no other table size than
16,777,220, no larger span than 3,000,000 and no more than 21 levels of forms:
they read outside the table or fill memory. Start's and the folder strip's
previews now have the 16 MB stack of `worker.rs`, as deep notes need it too.

### Small pictures (27 Dec 2026)

Found by reading MuPDF 1.27.2, not from an upstream fix. The change carries a
`Cove:` comment.

- `pixmap.c`: a picture made two pixels wide or high takes the second one from its
  own place. It came from a pixel further.

`mupdf_note_pictures.rs` in `crates/prev-pdf/tests` checks it.

### More of an ordinary page shows (27 Dec 2026)

As in Cove for the Mac. Each change carries a `Cove:` comment, but the one line in
`pdf-interpret.c`.

- `pdf-repair.c` reads only the newest copy of an object that a damaged file holds
  more than once. An older one could show, and the next save kept it.
- `draw-device.c`: a picture that cannot be read leaves out only itself. It ended the
  strip or tile, with all that came after it.
- `pdf-colorspace.c` keeps two palettes made of the same colors apart.
- `pdf-interpret.c`: a spacing command inside a text array no longer ends the page.
- `pdf-op-run.c` draws a pattern in letters and stencils as see-through as asked, as
  it did in shapes.
- `pdf-image.c`, `pdf-stream.c`: a fax or JBIG2 picture that does not say its depth is
  black and white.
- `pdf-page.c` opens a PDF whose page tree is just its only page. Adding or taking away
  a page there fails, as there is no list to change.

`pdf_find_and_render/page_features.rs` in `crates/prev-pdf/tests` checks them.

### Drawing on many threads (22 Dec 2026)

Threads that drew one typed page used to spend nine tenths of their time
waiting for MuPDF's global locks.

- `wrapper/context.c` uses Windows' slim lock (`SRWLOCK`), and drops a context
  before the locks it takes to do so.
- `fitz/memory.c` calls the system allocator, which is thread safe, without
  `FZ_LOCK_ALLOC`. It takes the lock only to scavenge the store when memory
  runs out.
- Reference counts (`fitz/context.h`, `fitz/store.c`, `fitz/path.c`) change
  with the compiler's atomic operations, not under that lock. Every count
  has to go through `fz_count_refs`, `fz_add_ref` or `fz_sub_ref`: a plain
  `++` or `--` on one would lose changes, and a plain read could let the last
  owner change an object another thread is still finishing with. These need
  Clang, which is what builds Cove.
- `fitz/draw-glyph.c` gives each context (one per thread) a small table of
  the letters it drew last, looked at before the shared cache and its lock.
  A purge of the shared cache bumps `purges`, which empties every table at
  its next use. Type 3 letters stay out, since closing their PDF destroys
  what they point to.
- `fitz/image.c` decodes a picture of up to ten million pixels whole for a
  screen tile and shares it, as it already did for JPEG alone. One thread
  decodes it while others that want it wait on one of eight `FZ_LOCK_DECODE`
  locks. A picture with a matte decodes its mask too, so it stays out: that
  would nest the locks. Tiles then match the page drawn in one piece, which
  parts decoded on their own did not
  (`tiles_of_a_picture_match_the_page_drawn_in_one_piece`).
- `fitz/font.c` fills a font's table of glyph numbers or glyph boxes before
  other threads can see it. `fitz/image.c` corrects the height in a JPEG's
  header in a copy, since other threads may be reading the original.

`many_threads_draw_the_same_pixels_as_one` in `prev-pdf` compares tiles
drawn on eight threads, while other PDFs open and close, with the same tiles
drawn alone. The long `store_race` tests, run by hand, look for crashes. After
a change here, also draw tiles on many threads with the C code built with
`CFLAGS=-fsanitize=thread`. When the Mac app, which has the same code, was tried
so (22 Dec 2026), only lcms2's `cmsD50_xyY` was named: it writes the same
constants every time and did so before these patches.

### libjpeg-turbo for JPEG pictures (29 Dec 2026)

`thirdparty/libjpeg-turbo` replaces the IJG library and the changes Cove had made to
it, as in the Mac app since 26 Dec. It holds the parts Cove needs of libjpeg-turbo
3.2.0, from https://github.com/libjpeg-turbo/libjpeg-turbo/releases (the archive's
SHA-256 is `6f30092cef9fb839779646608f4ee14ae3cbac989c47fa05e841b0841f09878e`): no
tools, tests, TurboJPEG interface or code for other processors. Two of its files are
changed: `src/jdhuff.c` (its quick way also works with restart markers, and a second way
to read large pictures is added at its end) and `src/jpegint.h` (the declaration of that
second way). `scripts/libjpeg-turbo` holds the three headers its own build would write.

- `simd/x86_64` is its code for SSE2 and AVX2, as published. It picks one of the two
  when it runs. `build.rs` has NASM assemble it, which `packaging/windows/nasm.zsh`
  builds.
- `source/fitz/jmemcust.c`, which gives the library MuPDF's memory, counts in `size_t`
  as libjpeg-turbo does.
- `fitz/filter-dct.c` copies decoded rows whole instead of a byte at a time.
- `fitz/filter-dct-rows.c` reads a large picture on two threads, the second one lent by
  Windows. See the note at its top; `mupdf_large_jpegs.rs` compares both ways.
- `fitz/photo-jpeg.c`, called from `vendor/mupdf/src/photo.rs`, reads a photo opened as
  a file with the same two threads, straight into the dots that are shown. It takes only
  what cameras make and refuses damaged files, which `prev-image` reads as before.

A picture with color at half size comes out slightly different at sharp color edges,
because the two libraries enlarge the color in different ways. This way is the one of
most browsers. `a_scan_keeps_its_exact_pixels` holds the sums of the pixels that
libjpeg-turbo's plain C code gives.

### Damaged files

- `pdf/pdf-link.c`: a bookmark or link to a page past the end leads to the last page.
  It used to fail, and with it the whole list of bookmarks.
- `pdf/pdf-graft.c`: a reference to an object the file does not have is nothing, as the
  PDF standard says. It used to stop every export and join of such a file.

### Random bytes (27 Dec 2026)

- `random.c`: `fz_memrnd` takes its bytes from Windows (`rand_s`) and throws when it
  gets none, so nothing is written. MuPDF's own generator and its place in
  `fz_context` are gone.

### Limits on what a page may ask for (27 Dec 2026)

Each change carries a `Cove:` comment.

- `pdf-layer.c`: all that a page shows shares ten million steps (`pdf-imp.h`) to
  find out which layers are hidden, counted on `pdf_document`. What is left when
  they run out shows. A group is looked up in the sorted list, not by reading it.
- `pdf-op-run.c`: the names of layers have a like limit, and as many layers end as
  began. After two million forms and patterns, the rest are
  left out and the page shows what it has. `pdf-run.c` starts the counts with the
  first thing drawn on a device (`pdf_started`).
- `path.c`: a shape has at most 2^27 numbers, 67 million points, and as many steps.
  `tests/mupdf_damaged_sizes.rs` checks this.
- `filter-lzw.c`: a string longer than a whole table can hold ends the data with an
  error. `tests/mupdf_lzw.rs` in `prev-pdf` checks this, and that ordinary data
  reads as before.
- `draw-scale-simple.c`: `insert_weight` leaves out a dot that rounding adds at the
  edge when its row of the table is full. Pictures of up to 2^18 dots a side get the
  same tables as before. `tests/mupdf_damaged_sizes.rs` checks one column.
- `filter-fax.c`: a picture whose data ends within a code hands nothing back to
  what comes after it. It counted one byte less than none.
- One picture has one budget of memory, `fz_picture_budget` in `image.c`: 1,200 MB
  if it takes less than 100 KB in the file, which is enough for a color A3 page at
  600 dots an inch in blocks of 16 x 16, and otherwise 4 GB or a quarter of the
  computer's memory. `stored` in `fz_compression_params` is that size, before any
  filter; `pdf-stream.c` sets it and holds the unpacked data to the budget too.
  - JPEG 2000 (`load-jpx.c`): the data, all that OpenJPEG holds and the finished
    picture. After the first refusal OpenJPEG gets nothing more, and the picture is
    left out. So `j2k.c` and `tcd.c` of OpenJPEG now look in three places whether
    they got what they asked for, and a code block starts with room for one
    segment, not ten.
  - JPEG in several scans (`filter-dct.c`): all that libjpeg holds and the finished
    picture.
- Limits that save time: 2^23 precincts and code blocks for a JPEG 2000 picture
  (`tcd.c`), a table of packets that its data could fill, or 64 MB (`pi.c`), and
  2^26 blocks of 8 x 8 for a JPEG after 64 scans. (All in `mupdf_picture_limits.rs`.)

### Protected files (27 Dec 2026)

- `pdf-stream.c`: where a file's streams are protected with AES, one whose data
  starts with `endstream` is empty, unless one also stands where its length says.
  `pdftk` and `mutool` give an empty stream a length of 32, and what stands behind
  it hid the rest of the page. A stream with a `Crypt` filter of its own is left
  as it was. `mupdf_protected.rs` checks it.

### Limits on the symbols of a JBIG2 scan (27 Dec 2026)

All in `thirdparty/jbig2dec`. A file past a limit ends with an error, as any
damaged scan does: the scan shows black and the page shows the rest. If the damage
is in the part that several scans share, the page is not drawn, as before. (Tests
in mupdf_damaged_sizes.)

- A symbol dictionary or a text region uses at most 2^22 symbols, its own and
  those it refers to, added up in 64 bits (`jbig2_sd_count_symbols`). So the code
  of a symbol has at most 22 bits (`jbig2_arith_iaid.c`).
- A pattern dictionary holds at most 65,536 patterns, as many as a halftone region
  can use. A page that grows is held to the 2 GB of any other picture, and a
  symbol is left out where its reference count would no longer fit.

### Limits on color profiles (27 Dec 2026)

A profile past a limit is left out, as any damaged one is: the page takes the
alternate color space or plain gray, RGB or CMYK. (Tests in mupdf_color_profiles.)

- `color-lcms.c`: a color profile has at most 64 MB, wherever it comes from.
  `pdf-colorspace.c` stops unpacking one at 100 MB, whatever length the file gives.
- `thirdparty/lcms2`: sizes have 32 bits. `cmstypes.c` refuses names whose length
  would not fit once each letter takes four bytes, in three places, and `cmslut.c`
  looks at the size of a color table before it multiplies.
  A profile has at most 64 processing elements, a set of curves at most 15
  channels (`cmstypes.c`), and tags may share data only until 8 times the size of
  the profile plus 1 MB has been read (`cmsio0.c`).

### Drawn letters beside a redaction (28 Dec 2026)

A Type 3 font without a list of its own takes what its letters name from the list
around the text. The sanitize filter writes a new list there, with only what the
text itself names, so such letters vanished or changed their font. In
`pdf-op-filter.c`, `keep_letter_resources` gives the font a copy with its own
list: what the letters that are still shown name, each after its operator. What
only removed letters drew leaves the file. Test: `text_beside_redactions.rs`.

### Text beside a redaction (28 Dec 2026)

What a redaction writes anew has to look as before, except under the marks. In
`pdf-op-filter.c` (test: `text_beside_redactions.rs`):

- `Tm_adjust` is a distance, turned into the units of `TJ` when it is written. A
  change of size or width in between moved the text after a gap.
- What a graphics state sets counts as written (`pdf_filter_gs_end`). Its font
  was written again under the name `ExtGState`, which no list has.
- A form starts with the font and lines of its caller (`pdf_set_filter_caller`),
  whose text state is written before (`FLUSH_TEXT_STATE`).
- A `Q` without a `q` is left out. In `pdf-op-run.c` it no longer takes away the
  level that the page starts with (`gbot`), which other readers never did.
- Text outside of `BT` and `ET` gets a block of its own (`filter_show`).
- `flush_tags` is a loop, and made-up names go on from the last (`last_name`).
- A form can show letters in the font of its caller, so what such a letter names
  is kept in the caller's list (`font_from`).

### Standard conformance (26 Dec 2026)

`tests/pdf_find_and_render/page_features.rs` in `prev-pdf` checks every
change below. Compare each with upstream before dropping it in an upgrade.

- `source/pdf/pdf-interpret.c`: a list of blend modes uses the first known one.
- `source/pdf/pdf-layer.c`: layer membership follows `/P` (upstream had AllOn
  and AnyOff the wrong way round) and evaluates `/VE`. Deleted layers are
  ignored.
- `source/fitz/path.c`: the bounds of a stroked path include a point closed at
  its start, so display lists no longer drop round dots.
- `thirdparty/jbig2dec`: intermediate halftone and generic regions stay
  available to later segments; refinement uses the right part of the page,
  works among Huffman codes and starts template 1 from the right context;
  symbol dictionaries can keep and reuse bitmap coding contexts; the long
  form of a segment header has the right length. A dictionary's memory follows
  the symbols it decodes, not the number it claims. Reference counts are
  atomic because several drawing threads share a global dictionary.
  `common/jbig2` holds ten test files from SerenityOS (BSD).

### PDFs of more than 2 GB (26 Dec 2026)

`seek_buffer` in `stream-open.c` cut the distance of a jump to 32 bits. In a PDF
of more than 2 GB held in memory, as Cove holds all of them, a jump from one end
to the other landed 4 GB away and the program crashed. This is a fault in MuPDF
1.27.2 itself; it moves by `ptrdiff_t` now. `mupdf_far_seek.rs` and
`pdf_find_and_render/large_file.rs` in `prev-pdf` check it.

### Limits on hostile files (26 Dec 2026)

- `source/fitz/image.c` refuses images above 4 GB once reduced for the page. For
  JPEG 2000 see "Limits on what a page may ask for".
- `source/fitz/draw-path.c` skips the dashes that are out of sight and always
  moves on, so a line of any length ends, and round joins stop at the precision
  of a float.
- `source/fitz/draw-device.c` paints at most about a thousand copies of a tile
  on one pixel. The result of an 8-bit alpha no longer changes after that.
- From MuPDF 1.28: `Tw` and `Tc` inside a text array (`pdf-interpret.c`). For its
  other fixes see "Security fixes from later MuPDF versions" above.
- `source/pdf/pdf-page.c` walks up a page tree of any depth once, not once for
  each inherited entry, and marks the nodes it has seen in a bit set.

### Drawing speed (26 Dec 2026)

Unless it says otherwise, a change here gives the same bytes as before. To check
one, draw the same pages with a build from before it and compare every byte.
The Mac's code for its own processor, its system's zlib and its helper threads are
not here; see "Vector code for Intel and AMD processors" below.

- `filter-flate.c` skips the checksum, whose result was ignored. The zlib written
  in Rust unpacks (`src/flate.rs`, called through `z-imp.h`), which the rest of
  Cove uses too; zlib's own files for that are gone. Both gave the same bytes and
  the same errors for 48,000 whole and damaged streams.
- `pixmap-imp.h` holds a table of colors already converted. Pictures, ink
  mixtures (`pixmap.c`, `colorspace.c`) and mesh shadings (`draw-mesh.c`,
  `shade.c`) use it instead of a hash with chains.
- `colorspace.c` makes each ICC conversion once for all threads, under
  `FZ_LOCK_LINK`.
- `draw-edge.c` paints solid and empty stretches without a mask. `draw-path.c`
  passes over lines above or below what is being drawn.
- `draw-glyph.c` draws letters without holding the shared cache and keeps
  outlined ones too. A Type 3 letter is kept per color space, apart for the
  screen, which has colors of its own, and a thread remembers 2048 letters of up
  to 4 KB each.
- `draw-mesh.c` converts the 256 colors of a gradient between inks once and looks
  them up, where the tint program ran for every pixel.
- `pdf-run.c` leaves out the extra layer around a page that never blends. The
  function that says whether a page has transparency is unchanged, because
  saving uses it.
- `pdf-unicode.c` goes through the shorter of a font's two lists of codes.
- `pdf-lex.c` reads plainly written numbers straight from the buffer. The result
  equals `fz_atof` to the last bit.
- Edges, dashes, gradients and turned pictures are placed by the page, not by the
  tile (`draw-edge.c`, `draw-path.c`, `draw-mesh.c`, `draw-affine.c`, `shade.c`), so
  tiles meet. `path.c` counts sharp corners and square ends in a stroke's bounds, so
  a list no longer skips lines whose tips show. These changed some edges slightly.

### Extreme pages (26 Dec 2026)

`pdf_find_and_render/patterns.rs` and `crowded_pages.rs` in `prev-pdf` check these.
All of them change what is drawn, and only for such pages:

- `draw-path.c` draws dashes far smaller than a pixel as one paler line.
- `draw-clip.c` is new. After 32 clips inside one another, further ones share a
  mask with 64 samples in a pixel, instead of a mask and a copy of the picture
  each. Fewer clips work as before.
- `draw-device.c` paints a pattern whose cells are up to a pixel in their average
  color, and a turned one with cells of up to 128 pixels as a texture that
  repeats without a seam. Cells that overlap, and knockout groups, take the old
  way. Tiles that land a thousandth of a pixel early no longer leave a gap.
- `pdf-op-run.c` replaces a pattern with cells below 0.01 of a point by its
  average, however many patterns it holds. It skips what a pattern paints out of
  sight, and does not draw a pattern inside itself. Clips and layers may be
  nested to any depth.
- `device.c` gives the place of a pattern's cell on the page as the clip inside
  it. It was a rectangle in the pattern's own units. `stext-device.c` reads it too.
- `draw-edge.c` cuts edges that end more than a million pixels away. Moving their
  ends turned them.
- `pdf-lex.c` reads a number with ten or more digits before the point as it is
  written, up to 3.4e38. Only its last 32 bits were used, as in Acrobat.

### Numbers and flat colors (26 Dec 2026)

- `pdf-object.c` keeps real numbers as doubles, with all the digits in the file
  (`pdf_to_double`). `pdf_to_real` still gives the same float to the last bit.
- `draw-device.c` rounds flat colors to the nearest level. They were rounded
  down, so that 0.98 came out as 249, not 250.

### Everyday pages (26 Dec 2026)

Threads that draw tiles of one page used to wait for each other. All of this
gives the same bytes as before.

- `font.c` draws letters without the FreeType lock. It keeps each letter's
  outline with its font, up to 2 MB each, at the one size that FreeType loads all
  of them at. Turning, moving, outlining and filling it are done by the same
  functions of FreeType, in a small library that each thread has of its own
  (`letter_pen` in the context). A letter that is not a plain outline, or whose
  matrix is extreme, takes the old way.
- `font.c` finds letters by name in a table (`fz_new_glyph_names`), made while a
  font's encoding is read. FreeType goes through every name each time.
- `list-device.c` keeps the color spaces and pens of a list once for each run, not
  at every change. In `store.c`, dropping a key owner takes the same lock as
  changing the number of keys, and `fz_remove_item` takes the size of what it
  removes off the total. A glyph box is published only once it is complete.
  `draw-device.c` remembers the last colors it converted and passes over letters
  above, below or beside the tile, by the boxes measured when the page was recorded.
- `pdf-type3.c` reads a letter of a Type 3 font when a page first shows it, if the
  font says how large its letters are. `pdf-page.c` and `pdf-link.c` find out
  where links go, and whether a page overprints, when somebody asks.
  `pdf-layer.c` makes the menu of layers then too.
- `pdf-xref.c` starts looking for an object in the section where it was last
  found, and returns one that is in memory without setting up an error frame. The
  index now notes deleted objects too, so that they stay deleted.
- `pdf-stream.c` passes on a picture whose only filter is written as a list.
- Premultiplied samples round to the nearest level and saturate at the alpha value.
- `image.c`: a picture that was mixed with a background color beforehand (Matte) is
  left alone where its mask is opaque.
- `filter-fax.c` decodes a whole row of a Group 4 fax from the places where the
  color changes. A row with anything odd in it, or at the end of the bytes at
  hand, is decoded one code at a time as before.

### Real PDFs that were drawn wrong (26 Dec 2026)

Each of these comes from a file of pdf.js that Cove drew unlike the other
readers.

- `pdf-xref.c` does not cut a huge number in the head of an old object table to
  an `int`, but makes the table anew (GHOSTSCRIPT-698804-1-fuzzed).
- `pdf-shade.c` does not draw a shading whose function wants another number of
  inputs (axial_shading_many_inputs). `pdf-function.c` refuses a stitching
  function without parts.
- `mupdf/src/system_font.rs` and `pdf-font.c` find Windows' own font for
  `Arial,Bold` and for the name of a subset, `ABCDEF+TimesNewRoman` (bug1050040).
  The codes of such a CID font are used as glyph numbers if the widths in the PDF
  fit those glyphs (issue2840, issue5244). A TrueType font without names of
  letters takes `g123` as a number (issue13316_reduced). A Japanese or Korean
  font that is not there gets a stand-in with the serifs its name implies.
- `pdf-interpret.c` narrows the origin of a letter in vertical text with the text
  (issue11555).
- `pdf-op-run.c` gives each form and pattern a path of its own, so that a clip or
  line left unfinished in one does not affect what follows (issue6413). A soft
  mask whose transfer function makes something of nothing covers everything, not
  only its form, and keeps that function for the next object
  (smask_alpha_oob_transfer).
- `draw-device.c` draws a line of width 0 one pixel wide, which ISO 32000 calls
  the thinnest line of the device (perf_paths_hairlines). It was a fifth of a
  pixel, and faint. Other thin lines are as before. `path.c` leaves room for
  that pixel and the sharp corners it makes, or a tile lost their tips.

### Fixes from reading all of the drawing code (26 Dec 2026)

Pictures in notes, round line ends and shared tables have a section above.

- `font.c`: the box of a letter is stored only when it is known. A letter made of
  a gradient lost whole tiles, as each thread measured it anew in the shared
  table (type3_glyph_error).
- `draw-device.c`: a clip of letters keeps what a group already holds under them;
  a pattern used at another place starts there; outlined and clipping letters
  left of or above the page are no longer a pixel off.
- `color-lcms.c` and `draw-mesh.c` keep colors past either end from wrapping round
  to the other. `draw-affine.c` and `draw-paint.c` paint a solid mask solidly, and
  the right pixel of a group in a knockout group.
- `draw-affine.c`: a picture is placed anew every 256 pixels across, and more often
  when a small picture is made much larger, because each step loses its fraction. A
  picture of one pixel, 400 pixels wide on the page, came out short on its left.
- `path.c`: a rectangle is the start of what follows it, and a curve that is a
  line is added once.
- `draw-clip.c` keeps a copy of a deep clip, for the many clips that may come and
  go on top of it, and works through a path with millions of edges in parts.

### Limits on fonts (27 Dec 2026)

All in `thirdparty/freetype`, far above any real font. A font or letter past a
limit ends with an error, as any damaged one does: the page shows a replacement
font, or leaves out the letter or its hints. (Tests in mupdf_font_limits.)

- Steps: a width is found within 1,000 commands (`t1decode.c`), a letter's
  skipped commands count toward its 20 million (`psintrp.c`), and the hints of a
  letter take 10 million steps, those within an instruction too (`ttinterp.c`).
- Parts: a letter has at most 1,024 parts, 100 levels deep (`ttgload.c`).
- Shared data: a font has at most 64 letter maps, and variants of letters
  (`ttcmap.c`), variations (`cffload.c`) and the dictionaries of a CID font
  (`cidload.c`) may share data only up to about the size of the font.

### Reading a document does not change it (28 Dec 2026)

MuPDF mended two things in the open document while only reading it, so Cove wrote
a file on close that nobody had edited. (Tests in pdf_editing, nobody_edited.)

- `pdf-outline.c`: `pdf_load_outline` follows `/First` and `/Next` only, with the
  same refusals as before, and never needs `/Parent`, `/Prev` or `/Last`. MuPDF's
  repair of these links and its editing of bookmarks are gone; Cove used neither.
- `pdf-form.c`: `pdf_load_field_value` replaces `pdf_field_value` and gives the
  caller a copy, also of an answer kept as a stream. `update_field_value` takes
  only a text as the old answer, so a stream, a name or a list can be cleared.
- A wrong number of pages is no longer corrected while reading; see the next part.

### The page shown is the page changed (28 Dec 2026)

A PDF keeps its pages in groups, and each group says how many it has. MuPDF
showed the pages by walking the groups, but deleted and inserted by those
numbers, so wrong ones led to another page. (Tests in pdf_editing, page_counts.)

- `pdf-page.c`: one walk through all groups lists the pages, and showing,
  counting, finding and changing pages all use it. `kind_of_kid` alone says what is
  a page, a group or neither. The walk changes nothing in the document, and the
  list holds every page there is, whatever the total in the document says.
- Before a page is put in or taken out, `pdf_settle_page_counts` puts wrong numbers
  right, and `pdf_find_page_place` refuses if the page found is not the page shown.
  The groups counted are those on the way to the page, not those `/Parent` names.
- A document that lists one group of pages in two places keeps its pages as they
  are: `page_group_twice` in `document.h`, asked by `PdfDocument::lists_pages_twice`.
- Trees too deep for a list are still read by their numbers, as before.

### Words, notes and memory of made-up files (27 Dec 2026)

Found by reading. Each change carries a `Cove:` comment. Ordinary files are far
below every limit here.

- `stext-device.c`, words that a tag gives for what is drawn (`/ActualText`):
  - The place made from a picture ends with its tag (`last.valid`). The tag around
    it went on with it, without a font, and read through an empty pointer.
  - Words sent when another tag begins are not sent again at the end of their own.
  - What is left of the words is a pointer into them (`rest`), and the end is
    compared from the back. Every row, and every letter of a row that differs, went
    through all of them. Two places counted bytes, or letters already sent, where
    letters that are left were meant: words in Khmer and Arabic got one too many.
- `filter-lzw.c`: data that ends inside a code ends before it. For GIF and old TIFF
  data that code was below zero and read in front of the table.
- `xml.c`, the reader of styled text:
  - The search for `<meta` goes on after the last `>`, not after the last `<meta`.
  - Text may have 1 MB beside the pictures in its tags, and Gumbo may take 128 MB.
    Past that the note has no drawing and the page shows the rest.
  - A tag inside 512 others is left out with all in it, and the rest of the note is
    shown: each level takes 2.7 KB of stack.
    Gumbo ends a text where 1,024 tags are open (`parser.c`).
  - Gumbo's error list is off: each error copied all open tags. Its tree goes with
    the pool, not one call inside another for each level.
  - Gumbo has decoded `&lt;` and the like already. They were decoded twice.
- `gumbo-parser`: the tag of a drawing or formula never decides how a table goes on
  (`parser.c`); a tag keeps its first 256 attributes (`tokenizer.c`).
- `css-parse.c`: 32 brackets inside each other, 32 selectors in a chain and 32
  conditions on a tag. A rule past that is dropped and the next one is read.
- `css-apply.c`: `match_selector` says when no parent higher up can match either.
  It tried every way to pick parents.
- `html-parse.c`:
  - A word of more than 2,000 bytes is kept in pieces, cut between letters and never
    before a mark. No line ends at a cut unless the style breaks words.
  - A PNG or GIF in a note has the memory of any other picture, `fz_picture_budget`.
- `load-gif.c`: frames are read a row at a time, and all together have as many dots
  as that budget has bytes. `load-png.c`: a color profile ends at 100 MB.
- `pdf-cmap.c`: a letter table holds at most 4 million numbers for codes that stand
  for several letters. `shade.c`: a gradient with more than 2^18 points in a row is
  left out. `draw-glyph.c`: a Type 3 letter more than 1,024 dots wide or high is
  drawn where it is visible and not kept, whatever its font size.
- `jbig2dec`:
  - A scan ends at 2^32 dots, made or joined (`jbig2_spend`), which are at most
    512 MB. That is an A0 page at 600 dots an inch with three layers over all of it.
    Data that has ended still gave dots.
  - A halftone grid has at most 2^20 columns and 2^26 points. A Huffman code has at
    most 16 bits, as many as its table.
  - The search for the end of a part of unknown length goes on where it stopped.
  - The list of pages notes its new size once it has it; a segment's number is read
    before the segment is let go; a number of 32 bits is put together unsigned.
- OpenJPEG:
  - A picture has at most 4 million packets that nothing is left for (`t2.c`). They
    went on after the end of the data, up to 34 million for each tile
    (CVE-2023-39327).
  - The tiles together look for packets at no more than 2^26 places (`pi.c`). A
    narrow precinct and a low one made that every dot of the picture.

`mupdf_styled_text.rs`, `mupdf_memory_limits.rs`, `mupdf_note_pictures.rs`,
`mupdf_picture_limits.rs`, `mupdf_damaged_sizes.rs`, `mupdf_lzw.rs` and
`find_visible_text.rs` in `crates/prev-pdf/tests` check these. A comment there names those that code without
these repairs may not run.

### Tables in the styled text of notes (28 Dec 2026)

Each change carries a `Cove:` comment. (Tests in mupdf_styled_tables.rs.)

- `html-layout.c`:
  - The grids of all tables of a note have at most 250,000 places together, 6 MB.
    A cell of 1,000 by 1,000 took a million, and tables inside others add up. Past
    that the note has no drawing and the page shows the rest.
  - A row that does not fit is laid out again lower down only if it is not inside
    another row. Each table inside another doubled the work. Such a row now starts
    where it belongs and is cut off at the end of the note.
  - What stands behind a box with a place of its own moves with its cell.
- `html-parse.c`: a table has at most 1,000 columns with a style.

### Lists that several pages or marks share (28 Dec 2026)

A list with a number can have several holders. MuPDF changed such lists in place,
so a change to one page or mark reached others. `pdf_cove_own_value`
(`pdf-annot.c`) gives the one that changes its own copy first, with all that is
written inside the list. (Tests in pdf_editing, shared_lists.)

- `pdf-annot.c`, `pdf-clean.c`: the list of marks of a page, when a mark is added
  or deleted and when a redaction takes a link away.
- `pdf-annot.c`: the border of a mark and its dashes.
- `pdf-form.c`: when the marks of a page are drawn into it, its list of marks and
  its lists of fonts, pictures and layers. The marks of two pages with one list
  were drawn on the first page only, and a page cut out of a flattened copy later
  took the marks of the others along, unseen.

### Damaged and made-up files end their work (28 Dec 2026)

Each change carries a `Cove:` comment. (Tests in `mupdf_slow_files.rs`, which
names the one that code without these repairs may not run.) Ordinary files are
drawn and written as before, byte for byte.

- `pdf-unicode.c`: a letter map that builds on another goes through the lists of
  both, the other one first. It went through every code of the font.
- `pdf-nametree.c`: a name is looked for once in each node. Two searches went into
  each, so every level doubled the work. `pdf_walked_before` in `pdf-page.c` is
  shared for it.
- `pdf-parse.c`, `pdf-object.c`: a dictionary of more than 101 entries is sorted once,
  when all are read (`pdf_cove_dict_add`). Each entry moved those behind it. The
  order and the entry that counts are those of `pdf_dict_put`.
- `pdf-parse.c`: the code of a language in a UTF-8 text is skipped with its closing
  mark, and not with letters after it.
- `pdf-xref.c`: a table with about 30,000 parts, or whose parts are joined again and
  again (`MAX_XREF_WORK`), is made anew by the repair.
- `pdf-write.c`: a picture without width or height is not written as a scan. The
  objects to keep are marked with a list, not with a call for each link.
- `draw-clip.c` keeps up to four copies of a deep clip, closer together toward the
  last clip. With one, a page that ended its clips one by one began anew each time.

### One net under the memory for a file (28 Dec 2026)

- `memory.c`: a block of 4 GB or more is refused, and one of 16 MB or more that
  would take what Cove was promised (`PagefileUsage`) past half of the PC's memory,
  once the store is emptied. The file gets an error, as when the system has no memory.
  OpenJPEG asks the system itself, within limits of its own.
- `buffer.c`: `fz_new_whole_file_buffer` makes a buffer outside the net, for the bytes
  of a file that Cove has read or saves (`wrapper/buffer.c`, `wrapper/pdf_document.c`).
  Growing by half, it asks for more than 4 GB from a file of 2.7 GB on.

`mupdf_memory_net.rs` in `crates/prev-pdf/tests` checks both.

### Fonts of damaged files (28 Dec 2026)

- `subset-cff.c`: a font within a font needs a private part, given in two whole numbers.
  Else the font stays as it is in the file.
  (`mupdf_damaged_sizes.rs`)

### Lengths and places that are not given (28 Dec 2026)

- `pdf-stream.c`: a `/Length` is never taken for more than the file has. With 100 GB
  in it, a protected file could not be read under the memory net.
- `pdf-op-filter.c`: text shown before any `BT` stands from the corner of the page.
  Its place was all zeros, and a redaction moved it.
- `pdf-appearance.c`: numbers missing at the end of `QuadPoints` of a redaction no
  longer draw it as far as a corner of the page.

### Data that breaks off (28 Dec 2026)

- `wrapper/pdf_object.c`: `mupdf_pdf_read_sound_stream` fails where MuPDF takes
  damaged data for the end. What a damaged page may use then stays in the file
  when another page is deleted. (Tests in pdf_editing, deleted_page.)

### Widths (28 Dec 2026)

Each change carries a `Cove:` comment. The tests are in `mupdf_fonts.rs`.

- `pdf-font.c`: the table of widths has at most 65,536 entries. It was as long as
  the highest letter number in the file; no TrueType or CFF font has more.
- `pdf-font.c`: the widths of one font (`W`, `W2`) are read until they cover a million
  codes or come in 200,000 ranges, each. The rest is ignored, and the page still
  draws.

### Text inside what fills or masks text (28 Dec 2026)

- `pdf-op-run.c`: text in the cells of a pattern no longer moves the text that they
  fill. `pdf_show_pattern` keeps the whole state of the text object, not only its
  place: by then the next letter may have been measured. `begin_softmask` does the
  same for the text in a soft mask. (Tests in `pdf_find_and_render/patterns.rs`.)

### Pictures that are all height, or too large (28 Dec 2026)

- `draw-unpack.c` unpacks several short rows of a picture at once, and `image.c`
  reads whole rows of a part of one as if they were a single row. The dots are the
  same. (Tests in `pdf_find_and_render/page_features.rs`.)
- `image.c` remembers for each size that a picture was too large to decode
  (`cove_refused` in `image.h`), so that not every part of a page finds it out
  again. `fz_opj_refuse` (`load-jpx.c`) says so for OpenJPEG's limits on blocks
  (`tcd.c`) and packets (`pi.c`), too. (Test in mupdf_picture_limits.)

### Quicker drawing of shapes and numbers (28 Dec 2026)

None of this changes a pixel. The tests are in `shape_edges.rs` and
`page_features.rs` in `prev-pdf/tests/pdf_find_and_render`.

- `draw-edge.c` works out a whole row of pixels at once: each edge writes down
  where it crosses the lines of samples in it, and each line is then sorted. The
  coverage is that of MuPDF's own way, line by line, which is still there for
  drawing without smooth edges.
- `draw-path.c` does not cut a curve, or a large part of one, into lines if it is
  wholly above or below the tile.
- `pdf-lex.c` reads a number that begins with a plus or a point as quickly as
  others, and to the same value.
- `pdf-font.c` goes over the widths of a font once, not twice.

### Vector code for Intel and AMD processors (29 Dec 2026)

The Mac's engine has such code for its own processor. These places have it here,
for SSE4.1, which every PC with Windows 11 has. The pixels are the same.

- `draw-scale-simple.c` scales pictures several samples at a time.
- `cmsintrp.c` of lcms2 turns whole rows of ink and wide colors into screen colors,
  and a run of one color once. Where a picture is transparent it now rounds to
  the nearest level. The division was cut off, at most one level away.
- `tcd.c` of OpenJPEG rounds four samples at a time.

Two parts use several cores, through `share-jobs.c`: the threads that Windows keeps
ready help the one that asks, which never waits for a helper to begin.

- `cmslut.c` of lcms2 fills the table of a color conversion.
- `thread.c` of OpenJPEG collects its jobs and shares them out. `load-jpx.c` allows
  one core for every 16 KB of the picture, and counts the memory of all of them.

## mupdf 0.8.0 (the Rust wrapper around MuPDF)

Archive SHA-256 `185fb74927a40c569b7152c01c73f4c0206059b8b3d37c7eb007cc3f63453b64`,
with only the calls Cove makes: about a fifth of it. AGPL-3.0.

- `src/device/native.rs`: Find watches MuPDF draw each page through a drawing device
  written in Rust. C calls it, and a Rust panic there ends the whole program. A label
  that is not valid UTF-8 was enough. `with_rust_device` now stops any panic. Strings
  are read lossily, a null pointer is empty, and unknown kinds, flags and blend modes
  become harmless ones (`unusual_labels_in_the_page_do_not_stop_find`).
- `src/pdf/widget.rs`: `request_appearance` asks for a form field's look to be written
  into the file. A local one is gone once the file closes.
- `src/pdf/annotation.rs`: `bounds` tells where a mark is drawn. Applying redactions
  needs it for note icons, which leave their `Rect` on a turned page.
- `src/pdf/document.rs`: `PdfDocument::from_reader` fills one private buffer that the
  stream keeps, so that a save reads the signed bytes even if another program cuts the
  file short. `wrapper/buffer.c` in `mupdf-sys` catches a failed allocation. After an
  upgrade check that `fz_open_buffer` still keeps the buffer (`opening_snapshot`).
- The image, pixmap and filter bindings take a soft mask of its own for each
  replacement, and the callback returns an owned image, so an old mask cannot be used
  again unseen. The sharpening tests cover it.
- `src/device/native.rs`, `src/device.rs`: a missing color, font name or list of
  letters no longer reaches Rust or MuPDF as a bad address. A color with too few
  numbers is refused, and a mask without a backdrop color starts black, as PDF says
  (`crates/prev-pdf/tests/mupdf_missing_colors.rs`).
- `src/text.rs`, `wrapper/text.c`: `TextSpan::letters` and `letter_box` give each letter's
  glyph and the box in which `filter_show_char` in `pdf-op-filter.c` looks for it when a
  page is redacted. The check of a redacted file compares letters by them: if upstream
  changes that box, change `wrapper/text.c` with it. The check leaves out pictures in
  colors that `pdf_add_image` cannot write (`Pixmap::has_spot_or_lab_colors`), which a
  redaction writes in others, and only compares dots of one color space
  (`Pixmap::color_space_name`).

## winit 0.30.13

Apache-2.0. Written anew for Windows with only what iced and Cove ask for, about a fifth
of it; a newer release cannot simply be put in its place.

- `src/runner.rs`, `messages.rs`, `window.rs`, `state.rs`: the message loop and one window.
- `src/wheel.rs`, `src/platform/wheel.rs`: a wheel's messages become whole notches that
  grow quicker while it is spun fast for long. After 550 ms and 500 points the boost rises
  to 3 times over 1.2 seconds and to 12 times by five seconds, and fades below 550 points
  a second. A pause, a turn or a moved pointer starts over. A touchpad's become plain
  pixels and its pinch a zoom.
- `src/keyboard.rs`, `src/layout.rs`: what each key types in the layout in use, letter
  shortcuts on every keyboard, accent keys, letters that come without a key (Alt and a
  number) and an emoji another program types in two halves. `src/ime.rs`: composing.
- `src/platform/buttons.rs`: which mouse buttons are down, and whether the last press
  brought its window forward (`press_raised_window`), so that a tap with the pen then
  leaves no dot. `src/platform/pinch.rs`:
  whether the pointer is over a page or a picture, the only places that zoom.
- `CursorIcon::Pointer`, which iced's own buttons and menus ask for, shows the standard
  arrow, and `CursorIcon::Alias`, which pages and notes ask for over links, the hand.

## iced_winit 0.14.1

MIT.

- `src/lib.rs`: a window takes in all its input and is laid out and drawn once for each
  picture the screen shows (`prev_windows::pacing::ready`). Other windows keep their
  widgets until they need them. What the pointer does within 8 ms is taken in at once,
  so a mouse that reports 1000 times a second does not build the window anew each time.
  Windows' second account of every mouse and key (`DeviceEvents`) is off. A new window
  is drawn once before it is shown.
- `src/input.rs`: each event keeps the place the pointer had. A quick click on a
  thumbnail and then on Rotate used to turn the photo before it twice. Run the
  `batched_clicks` and `batched_input` tests. What came before a release is told first,
  while the button still counts as down: a page let go of in mid-drag used to stop dead.
- `src/window.rs`: when `prev_windows::graphics::lost` says the graphics card is gone,
  `WindowManager::draw_anew` drops everything drawn with it, in every window, before it
  makes any of it again. To try it, build `prev` with `--features trials` and set
  `COVE_LOSE_GRAPHICS` to a number of seconds.
- `src/fingers.rs`: fingers scroll, glide, zoom, press and hold, and a pen draws. What a
  finger does before the widgets know that it is there is put off, not lost.
- `src/conversion.rs`: a window's place on the desktop is told in points of the main
  display. Windows shows each display at a scale of its own, and a place has to mean
  the same on all of them.

## iced_wgpu 0.14.0

MIT.

- `src/window/compositor.rs`: DirectX 12 alone, on the adapter Windows names first, or
  Windows' own software when no device can be had from it. A surface knows its window,
  so that `prev_windows::pacing` can say when the screen takes the next picture.
  `present` reports a card that went away as `Lost` instead of ending the program.
  `get_ready` starts the card on a thread of its own before there is a window.
- `src/triangle.rs`, `src/triangle/msaa.rs`: shapes are drawn four times finer in a
  picture only as big as the part of the window they show in, not the whole window for
  every layer (`gpu_shapes`).
- `src/image`, `src/shader`: pictures drawn pixel for pixel copy their texels, and what
  is the same all over a box is worked out once. Without a graphics card a page draws
  about four times as fast (`gpu_paint`).
- `src/image`: entries nobody used are let go on every frame, the atlas shrinks into a
  smaller texture, the worker lets go of large buffers, and the memory pictures take is
  counted once for all who use it.
- `src/lib.rs`, `src/geometry.rs`: everything is drawn at the strength set in
  `iced_graphics::afterimage`, and noted there while it records.
- Hooks count what each frame sends and uploads, for `prev-frame-timing`.

`src/text.rs` in `iced_wgpu` keeps one font scaler for each renderer instead
of making one for every group of text in every frame. When the glyph atlas is
full, that group is left out and later groups keep their own places. Before,
the count went wrong and drawing stopped Cove
(`text_too_large_for_the_glyph_atlas_leaves_other_text_in_place`).

## iced_tiny_skia 0.14.1

MIT. It draws when there is no Direct3D at all, and in the headless tests, so its clipping,
rounded corners and places follow what `iced_wgpu` draws in a window.

- `src/engine.rs`: a shadow stays inside its layer, so a page's no longer covers the
  reading bar. `Mesh::Solid` triangles are drawn, so the laser pointer's trail shows.
- `src/lib.rs`, `src/geometry.rs`: `afterimage`, as in `iced_wgpu`.

## wgpu-hal 27.0.4

Archive SHA-256 `5b21cb61c57ee198bc4aff71aeadff4cbb80b927beb912506af9c780d64313ce`.
MIT or Apache-2.0. DirectX 12 alone, and of that only what `iced_wgpu`, `cryoglyph` 0.1.0
and `wgpu-core` 27.0.3 ask for. Anything else ends in `unasked()`, which no compiler
finds: after a change to what Cove draws with, or a newer one of those three, run
`one_of_everything_is_drawn` (in `iced_wgpu`) and `gpu_compiled`, `gpu_paint` and
`gpu_shapes` (in `prev-app`) on Windows.

- `src/dx12/compiled.rs` and `compiled.bin` hold the programs Cove draws with as FXC
  compiles them, which it did anew at every start, for a fifth of a second.
  `compile_fxc` looks there first, by everything a program is made from, and
  loads FXC only for one that is missing. After such a change the test `gpu_compiled`
  fails, leaves the new `compiled.bin`, and says where it goes. Until then Cove only
  starts more slowly.
- `src/dx12/instance.rs`: asked for a card to draw a window with, it looks no further than
  the first that can. Looking at one starts it, which in a laptop with two takes
  long and warms it.
- `src/dx12/mod.rs`: a window that grows shows its last picture as it was
  (`DXGI_SCALING_NONE`), not stretched, and `Surface::set_background` colours the
  rest until the next picture.
- `src/dx12/suballocation.rs`: the memory of a picture's upload is given back.

## usvg, resvg 0.46.0 and simplecss 0.2.2

These read and draw SVG. The first commit of each folder is the crates.io
archive as published, so `git log -p vendor/usvg vendor/resvg
vendor/simplecss` shows every change of ours. SHA-256 of the archives:

- usvg `e419dff010bb12512b0ae9e3d2f318dfbdf0167fde7eb05465134d4e8756076f`
- resvg `b563218631706d614e23059436526d005b50ab5f2d506b55a17eb65c5eb83419`
- simplecss `7a9c6883ca9c3c7c90e888de77b7a5c849c779d25d74a1269b0218b14e8b136c`

Their licenses (Apache-2.0 or MIT) are in each folder.

A short file can stand for endless work: links in a ring, patterns in
patterns, style rules that multiply. A full stack or a refused request for
memory ends Cove with everything open in it. A check in front cannot see
which clip, mask or pattern each part really uses, so the packages count
themselves. What passes a limit is an error, never half a drawing.

**usvg** has `parser/limits.rs`. `Options::limits` counts parts, bytes, steps
of searching, depth and time for a drawing with all drawings in it. There is
no limit on the parts alone: each counts as 400 bytes, and the bytes have one.
Plots with 400,000 marks are drawn that way. Depth is
also written into each finished group (`Group::levels`), because a clip or
pattern made once can be used deeper. A chain of `href` ends after 64 links,
`numOctaves` at 32, a `feConvolveMatrix` at 4096 cells. A line wider than ten
million units loses its dashes. Lists of paints, clips, masks and filters
visit shared parts once.

**simplecss** gives each selector of a rule its own copy of the declarations,
and goes one call deeper for each part of a selector. `parse_more_within`
counts both.

**resvg** has `limits.rs` and `render_within`, with a limit for the memory of
all layers, masks, tiles and filter steps alive at once, a time limit and a
question whether the picture is still wanted. Two more changes are for
ordinary drawings:

- `filter/mod.rs`: a layer is cut to the surroundings of the canvas, but the
  filter's region was not. At high zoom an inner shadow then met pictures of
  different sizes and stopped. Both are cut now.
- `path.rs`: a photo that fills a shape is a pattern tile as large as the
  shape. A tile of more than 64 million dots is made smaller.

Two repairs change how a drawing looks, on purpose, to what the SVG standard
says: a spot light took its height from the left edge of the filter's region
(`filter/mod.rs`), and the scale of a displacement map was applied twice
(`filter/displacement_map.rs`).

`text/layout.rs` in usvg hands `rustybuzz` at most 2,000 letters at a time,
because it goes one call deeper for each joined letter. With kerning turned off
and a font that has a `kern` or `kerx` table, `rustybuzz` leaves Hebrew and
Arabic in the wrong order; that text keeps its kerning now. Text after a
paragraph mark (U+2029) was missing. A font that is asked for one missing
letter gives only what is missing: on Windows the one for an emoji has every
other letter too, and took the whole line. (`door_tests` in `prev-image`.)

`morphology.rs` looks along rows, then along columns, with the same result.

When updating, compare many drawings, old against new, dot for dot.

## cryoglyph 0.1.0

MIT, Apache 2.0 or Zlib. It draws text for `iced_wgpu`. Examples and benchmarks are left
out.

- `src/text_atlas.rs`, `src/text_render.rs`: the sheet of letters is kept in memory too,
  and the part that is new goes to the graphics card once for each group of text. Each
  letter went alone, in a buffer of its own, and a sheet that grew drew all its letters
  again. The pictures are the same.

## cosmic-text 0.15.0

This shapes and lays out all text in the window. The first commit of the folder
is the crates.io archive as published (SHA-256
`173852283a9a57a3cbe365d86e74dc428a09c50421477d5ad6fe9d9509e37737`), without
`.gitattributes` and `.gitignore`, which would act on this repository. The folders
`fonts`, `sample`, `screenshots`, `tests` and `benches`, with their entries in
`Cargo.toml`, were taken out later: Cove builds none of them. Its
licenses (MIT or Apache-2.0) are in the folder. Both changes are in
`src/shape.rs`, and neither touches the text itself:

- A line holding a hidden separator (U+2029, U+0085, U+001C to U+001E) with
  English on one side and Hebrew or Arabic on the other ended Cove. The whole
  line now takes the direction of its first part.
- `harfrust` 0.3.2 counts the letters of a syllable in an Indian script in one
  byte and stopped at a longer one. A word of more than 80 letters in such a
  script is now shaped in parts, between two graphemes where it can be.

(The Mac's `prev-speed` has a test for both, `unusual_text`. It is not here.)
