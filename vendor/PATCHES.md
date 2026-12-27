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
gone as well, such as e-books, Office files, barcodes and font subsetting (68 of them),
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
  was written past its end. The key now holds the kind of colorspace, and
  separation and indexed ones are not kept at all. Only Type 3 letters need
  this here; a letter with outlines is a mask and still shares one copy.
- JPEG profiles (bug 709561, `88047647`): `fitz/load-jpeg.c` refuses a photo
  whose color profile disagrees with its number of samples a pixel.
- Deep nesting (`5ecaa8a0`): `pdf_cycle` in `pdf/pdf-object.c` stops after 256
  levels, direct objects included, because each level is a call of its own.
  `pdf_lookup_page_loc_imp` and `pdf_lookup_page_number_slow` in
  `pdf/pdf-page.c` mark visited objects as bits, so a deep page tree still
  opens and takes time in proportion to its depth.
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
- `pdf/pdf-function.c`: `interpolate_sample` works out one side, not two equal
  ones, when a value is on a sample. The work doubled with every input.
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

`crates/prev-pdf/tests/pdf_editing/redaction_leftovers.rs` checks saved files,
and `mupdf_hostile.rs` the two small functions on their own. Never run the old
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
- `pdf-graft.c`: copies from a list of what is left, not by recursion, which
  stopped after about 120 bookmarks in a row.
- `pdf-object.c`: a space follows an empty name, which otherwise took the value
  after it as its name.
- `pdf-write.c`:
  - The hex filter comes off a copy of a filter list. Streams that shared the
    list could not be read once the first was written.
  - An object that cannot be read is left out of a full save when nothing leads
    to it (`object_in_use`). One in use still stops the save.
  - `pdf_write_document` knows of bytes before the PDF header, as
    `pdf_save_document` did, so a signed file with some can be added to.
- `pdf-xref.c`: a table whose entries take no bytes is refused, and so is
  another table once those read have 33 million entries together
  (`pdf_xref_has_room`). MuPDF then rebuilds the table from the file.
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

`crates/prev-pdf/tests/pdf_editing/odd_marks.rs` checks saved files, and
`mupdf_endless.rs` how much is drawn.

### Forms that draw themselves (27 Dec 2026)

`pdf-clean.c` tells the sanitize and picture filters which forms their content
is inside of (`form_ancestors`, set by `pdf_set_filter_ancestors`). Only the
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
  its cell. `draw-device.c`: when the steps make over four million copies,
  `whole_steps_in_a_pixel` puts them a pixel apart, which still covers every
  pixel. A see-through pattern of that kind can be slightly lighter.
- `draw-device.c`: large letters look up their state again after each one drawn
  as a path. That can enlarge the stack of clips, which frees the old one.
- `draw-path.c`:
  - `fz_dash_skip` passes the hidden part of a dashed line with `fmod`, and the
    part in view is measured again. A far end left nothing of it, or counted
    dashes for ever. Lengths along the line are `double`.
  - A line is drawn solid when the area in view is over 100,000 times as long
    as its dashes, as it is for one as wide as a number can be.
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
  Of the inputs that lie between two entries, the first 12 are mixed exactly and
  the rest take the nearer entry; each one doubled the work. `true` and `false`
  in a calculator function are put on its stack.
- `html-parse.c`: `<col span>` stops at 1,000, like `rowspan` and `colspan`.
- `pdf-op-run.c`:
  - A page stops with an error after a million forms and patterns. The count,
    `content_runs`, is a new field of `fz_device` (`device.h`), because a letter
    the page draws has a processor of its own on the same device.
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

### Small pictures and layers in lists (27 Dec 2026)

Found by reading MuPDF 1.27.2, not from an upstream fix. Each change carries a
`Cove:` comment.

- `pixmap.c`: a picture made two pixels wide or high takes the second one from its
  own place. It came from a pixel further.
- `pdf-layer.c`, `pdf-op-run.c`: a layer named by lists of lists is worked out in
  1,000 steps at most. After that it shows, and begins and ends without its names.

`mupdf_note_pictures.rs` and `mupdf_endless.rs` in `crates/prev-pdf/tests` check them.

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

### Faster scans

`fitz/filter-dct.c` copies decoded rows whole instead of a byte at a time. In
`thirdparty/libjpeg`, `jidctint.c` does the 8x8 and 16x16 transforms on eight
columns or rows at once and `jdcolor.c` converts eight pixels at once, with SSE4.1.
The arithmetic is the library's own, so the pixels do not change; coefficients too
large for 32 bits, which only a damaged file has, still go to the C code.
`a_scan_keeps_its_exact_pixels` holds the sums of the unmodified decoder's pixels.

### Damaged files

- `pdf/pdf-link.c`: a bookmark or link to a page past the end leads to the last page.
  It used to fail, and with it the whole list of bookmarks.
- `pdf/pdf-graft.c`: a reference to an object the file does not have is nothing, as the
  PDF standard says. It used to stop every export and join of such a file.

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
- `src/platform/buttons.rs`: which mouse buttons are down. `src/platform/pinch.rs`:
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
