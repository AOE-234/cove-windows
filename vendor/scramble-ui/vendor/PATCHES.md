# The two iced libraries kept here

## iced_graphics 0.14.0 and iced_widget 0.14.2

Copied from crates.io, MIT (see each one's `LICENSE`), and cut down to what this library
and Cove use: no touch, no other system's keys, and about half of the controls. Cargo
applies `[patch.crates-io]` only in the top level workspace, so this crate's `Cargo.toml`
and Cove's both point here. A newer release cannot simply be put in their place; compare
the two and bring over by hand what helps.

**Text.** iced takes text to run from left to right. Here the cursor, the selection, the
arrow keys and a press are right in Hebrew and Arabic too (`iced_graphics/src/text.rs`,
`text/paragraph.rs`, `text/editor.rs`, `iced_widget/src/text_input.rs`). A place in a
paragraph counts from the paragraph's start, not its line's, so words picked after a line
break are the right ones. A selection in a line that mixes directions is one box for each
run of selected letters, so the letters between them stay unshaded. `highlights` in
`paragraph.rs` and `text/rich.rs` draws search marks on text already laid out. Tests in
`src/font.rs`. Roboto Flex has no slanted letters, so
those are made from the upright ones.

**The one-line text box** (`iced_widget/src/text_input.rs` and `text_input/`) is Cove's
own. Accents that do not combine keep their letter, pasted lines keep a space between
them, a double press picks one word, a long name stays where it was pressed, and a
`placeholder_align` puts the hint on the interface's side.

**The text editor** (`text_editor.rs`) does the same for accents, follows a selection past
its edge and scrolls there, and reads a long text back in one copy. Ctrl+Backspace and
Ctrl+Delete take a word, Shift and a click move the end of the selection, and a drag from a
double press goes on by whole words.

**Markdown** (`markdown.rs`) is Cove's own reader over `pulldown-cmark`: every word is
shown, indented passages, text inside HTML and words beside a picture too; simple formulas
are written in ordinary characters, in Cambria; replies that stream in reuse what is finished; and
nesting without end stays shallow. HTML gives raised, lowered and struck out words, pictures,
lists and check boxes. Words between angle brackets that are no HTML are shown as they are
written; a tag of one letter is hidden also with a bare word HTML knows, as in
`<a href="x" download>`, and `a <b and c> d` stays.

**Scrolling** (`scrollable.rs`, `scrollable/hand.rs`): the reader can lock an axis, set the
wheel's speed, drag the page by hand, and give a new view its offset before the first
picture. A slow frame shortens the glide after a drag by hand and does not end it
(`tests/hand_glide.rs`). A held page follows the pointer past the window's edge while the
button is down. A change of modifier keys lets the content have the wheel, so that Ctrl and
the wheel zoom at once.

**Buttons, sliders, tooltips.** A button works out its hover and press when it is drawn, so
one built anew on every layout still repaints, and it forgets a press it lost. A slider
tells the end of a change made with keys or the wheel, not only the mouse, and a press on its handle
leaves the value as it is. A switch's knob and colors glide across in 0.12 seconds, and are
there at once with Reduced Motion or when another setting's switch takes the place of this
one (`tests/switch_glide.rs`). A tooltip closes
when its control is pressed, gives way to an open menu, and once one has shown the next
within 400 ms opens at once.

**Tables** (`table.rs`): the header is square at the bottom, where the line under it runs
the full width, and round only at the top.

**Fading** (`iced_graphics/src/afterimage.rs`, with helpers in `color.rs`, `image.rs`,
`mesh.rs` and `text.rs`): whatever is drawn can be shown at less than full strength, and
recorded and drawn again later. `src/fade.rs` fades menus, panels and dialogs with it. The
kept `iced_wgpu` and `iced_tiny_skia` of Cove read it.

**Choosing how to draw** (`iced_graphics/src/compositor.rs`): the graphics card, then the
processor, whatever `ICED_BACKEND` says.

`iced_widget::overlay` is empty, but iced names it.
