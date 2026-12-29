//! Reads Markdown into pieces and lays them out.
use crate::core::alignment;
use crate::core::border;
use crate::core::font::{self, Font};
use crate::core::padding;
use crate::core::{Color, Length, Padding, Pixels, color};
use crate::{
    Renderer, Theme, checkbox, column, container, rich_text, row, rule,
    scrollable, span, text,
};

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::mem;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

pub use crate::core::text::Highlight;
pub use pulldown_cmark::{Alignment, HeadingLevel};

/// Where a link or a picture points.
pub type Uri = String;

type Element<'a, Message> = crate::core::Element<'a, Message, Theme, Renderer>;

/// Markdown that arrives bit by bit, such as an answer being written.
#[derive(Debug, Default)]
pub struct Content {
    source: String,
    items: Vec<Item>,
    /// How much of `source`, and how many of `items`, more text cannot
    /// change: everything before the last two blocks. A `2` below a list is
    /// a paragraph until its dot arrives and makes it part of the list.
    settled: (usize, usize),
    references: HashMap<String, String>,
    /// Every reference a link asked for that was not defined above it.
    asked: HashSet<String>,
}

impl Content {
    /// Reads the given Markdown.
    pub fn parse(markdown: &str) -> Self {
        let mut content = Self::default();
        content.push_str(markdown);
        content
    }

    /// Adds more Markdown at the end. Only the last blocks are read again.
    pub fn push_str(&mut self, markdown: &str) {
        self.source.push_str(markdown);

        if self.read_on() {
            // A link further up points to something defined only now.
            self.settled = (0, 0);
            let _ = self.read_on();
        }
    }

    /// Reads from the settled part on. Returns whether a definition changed
    /// that a link asked for.
    fn read_on(&mut self) -> bool {
        let (mut from, items) = self.settled;
        self.items.truncate(items);
        if from == 0 {
            from = front_matter(&self.source);
        }

        let unread = &self.source[from..];
        let asked = Rc::default();
        let reader = Reader::new(
            unread,
            Links {
                known: self.references.clone(),
                asked: Rc::clone(&asked),
            },
        );

        let mut defined = Vec::new();
        for (name, definition) in reader.events.reference_definitions().iter() {
            if self.references.get(name) != Some(&definition.dest.to_string()) {
                defined.push((name.to_owned(), definition.dest.to_string()));
            }
        }

        let mut last = self.settled;
        for (item, block) in reader {
            if from + block != last.0 {
                self.settled = last;
                last = (from + block, self.items.len());
            }
            self.items.push(item);
        }

        self.asked.extend(asked.take());
        let changed = defined.iter().any(|(name, _)| self.asked.contains(name));
        self.references.extend(defined);
        changed
    }

    /// Everything read so far, ready for [`view`].
    pub fn items(&self) -> &[Item] {
        &self.items
    }
}

/// A piece of Markdown.
#[derive(Debug, Clone)]
pub enum Item {
    /// A heading.
    Heading(HeadingLevel, Text),
    /// A paragraph.
    Paragraph(Text),
    /// A code block.
    CodeBlock {
        /// The language it names, if any. Lines that are only indented have
        /// an empty one.
        language: Option<String>,
        /// The code itself.
        code: String,
    },
    /// A list.
    List {
        /// The first number of the list, if it is ordered.
        start: Option<u64>,
        /// The items of the list.
        bullets: Vec<Bullet>,
    },
    /// A picture.
    Image {
        /// Where the picture is.
        url: Uri,
        /// Its title.
        title: String,
        /// The words to show in its place.
        alt: Text,
    },
    /// A quote.
    Quote(Vec<Item>),
    /// A line across the page.
    Rule,
    /// A table.
    Table {
        /// The columns of the table.
        columns: Vec<Column>,
        /// The rows of the table.
        rows: Vec<Row>,
    },
    /// A display math equation (`$$…$$`).
    DisplayMath(String),
}

/// The column of a table.
#[derive(Debug, Clone)]
pub struct Column {
    /// The header of the column.
    pub header: Vec<Item>,
    /// The alignment of the column.
    pub alignment: Alignment,
}

/// The row of a table.
#[derive(Debug, Clone)]
pub struct Row {
    cells: Vec<Vec<Item>>,
}

impl Row {
    /// Parsed content of each cell, in column order.
    pub fn cells(&self) -> &[Vec<Item>] {
        &self.cells
    }
}

/// Words with their formatting.
#[derive(Debug, Clone)]
pub struct Text {
    spans: Vec<Span>,
    last_style: Cell<Option<Style>>,
    last_styled_spans: RefCell<Arc<[text::Span<'static, Uri>]>>,
}

impl Text {
    fn new(spans: Vec<Span>) -> Self {
        Self {
            spans,
            last_style: Cell::default(),
            last_styled_spans: RefCell::default(),
        }
    }

    /// The displayed text, without link destinations or formatting delimiters.
    pub fn plain_text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    /// The spans [`rich_text()`] draws, kept until the [`Style`] changes.
    pub fn spans(&self, style: Style) -> Arc<[text::Span<'static, Uri>]> {
        if Some(style) != self.last_style.get() {
            *self.last_styled_spans.borrow_mut() =
                self.spans.iter().map(|span| span.view(&style)).collect();

            self.last_style.set(Some(style));
        }

        self.last_styled_spans.borrow().clone()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Span {
    text: String,
    look: Look,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Look {
    strong: bool,
    emphasis: bool,
    strikethrough: bool,
    code: bool,
    /// Part of a formula.
    math: bool,
    /// A subscript in letters that have no lowered form.
    small: bool,
    /// The box of a task, ticked or not.
    mark: bool,
    link: Option<Uri>,
}

/// The letters of formulas: Windows' own, and Word's for its equations.
const MATH_FAMILY: font::Family = font::Family::Name("Cambria");

/// Has a ticked and an empty box that belong together. Without its name the
/// ticked one comes from the font of the colored pictures.
const MARK_FAMILY: font::Family = font::Family::Name("Segoe UI Symbol");

impl Span {
    /// The same span with other letters, those with a style of their own as
    /// a formula has them.
    fn with_letters(
        &self,
        letters: Vec<(char, Option<MathStyle>)>,
    ) -> Vec<Span> {
        letters
            .chunk_by(|(_, a), (_, b)| a == b)
            .map(|run| Span {
                text: run.iter().map(|(c, _)| c).collect(),
                look: match run[0].1 {
                    Some(style) if !self.look.math => Look {
                        emphasis: style.italic,
                        small: style.small,
                        code: false,
                        math: true,
                        ..self.look.clone()
                    },
                    _ => self.look.clone(),
                },
            })
            .collect()
    }

    fn view(&self, style: &Style) -> text::Span<'static, Uri> {
        let look = &self.look;
        let span = span(self.text.clone()).strikethrough(look.strikethrough);

        let span = if look.mark {
            span.font(Font {
                family: MARK_FAMILY,
                ..Font::default()
            })
        } else if look.code {
            span.font(style.inline_code_font)
                .color(style.inline_code_color)
                .background(style.inline_code_highlight.background)
                .border(style.inline_code_highlight.border)
                .padding(style.inline_code_padding)
        } else if look.strong || look.emphasis || look.math {
            span.font(Font {
                family: if look.math {
                    MATH_FAMILY
                } else {
                    style.font.family
                },
                weight: match style.font.weight {
                    _ if look.strong => font::Weight::Bold,
                    // Cambria is regular or bold, with nothing between.
                    font::Weight::Semibold if look.math => font::Weight::Bold,
                    weight => weight,
                },
                style: if look.emphasis {
                    font::Style::Italic
                } else {
                    font::Style::Normal
                },
                ..style.font
            })
        } else {
            span.font(style.font)
        };

        let span = if look.small {
            span.size(style.subscript_size)
        } else {
            span
        };

        match &look.link {
            Some(link) => span.color(style.link_color).link(link.clone()),
            None => span,
        }
    }
}

/// The item of a list.
#[derive(Debug, Clone)]
pub enum Bullet {
    /// A simple bullet point.
    Point {
        /// The contents of the bullet point.
        items: Vec<Item>,
    },
    /// A task.
    Task {
        /// The contents of the task.
        items: Vec<Item>,
        /// Whether the task is done or not.
        done: bool,
    },
}

impl Bullet {
    fn items(&self) -> &[Item] {
        match self {
            Bullet::Point { items } | Bullet::Task { items, .. } => items,
        }
    }

    fn push(&mut self, item: Item) {
        let (Bullet::Point { items } | Bullet::Task { items, .. }) = self;

        items.push(item);
    }
}

/// Reads the given Markdown.
pub fn parse(markdown: &str) -> impl Iterator<Item = Item> + '_ {
    let start = front_matter(markdown);
    Reader::new(&markdown[start..], Links::default()).map(|(item, _)| item)
}

/// Where the information about a document that it may begin with ends: lines
/// between two `---` or `+++`, which are not shown. Further down such lines
/// are dividers and words like any other, and so they are around anything but
/// information: a person's own words are never left out.
pub fn front_matter(markdown: &str) -> usize {
    if !markdown.starts_with("---") && !markdown.starts_with("+++") {
        return 0;
    }
    let options = Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS;
    match Parser::new_ext(markdown, options).into_offset_iter().next() {
        Some((Event::Start(Tag::MetadataBlock(_)), block))
            if is_information(&markdown[block.clone()]) =>
        {
            block.end
        }
        _ => 0,
    }
}

/// Whether the lines between the first and the last are all like `name: value`.
fn is_information(block: &str) -> bool {
    let count = block.trim_end().lines().count();
    let mut named = false;
    block.lines().take(count - 1).skip(1).all(|line| {
        let is_name = |name: &str| {
            let words = name.split_whitespace().count();
            (1..=3).contains(&words) && name.chars().count() <= 40
        };
        let value = line.split_once(": ").or_else(|| line.split_once('='));
        let name = line.trim_end().strip_suffix(':');
        let name = value.map(|(name, _)| name).or(name);
        if line.trim().is_empty() || line.starts_with(['#', '[']) {
            true
        } else if line.starts_with([' ', '\t']) || line.starts_with("- ") {
            named
        } else {
            named = name.is_some_and(is_name);
            named
        }
    })
}

/// How deep quotes and lists go into one another before the rest stays at
/// that depth. Each level takes a share of the window thread's stack, which
/// is one megabyte, and a file can hold a line of a thousand `>`.
const DEEPEST: usize = 24;

/// How many `<sup>`, `<sub>` and `<del>` go into one another before the next
/// is shown as it is written. Closing one reads everything inside it again.
const DEEPEST_SHIFT: usize = 8;

/// What the parser asks about a link to a name it has not seen defined.
#[derive(Default)]
struct Links {
    known: HashMap<String, String>,
    asked: Rc<RefCell<HashSet<String>>>,
}

impl<'a> pulldown_cmark::BrokenLinkCallback<'a> for Links {
    fn handle_broken_link(
        &mut self,
        link: pulldown_cmark::BrokenLink<'a>,
    ) -> Option<(pulldown_cmark::CowStr<'a>, pulldown_cmark::CowStr<'a>)> {
        let url = self.known.get(link.reference.as_ref()).cloned();
        let _ = self.asked.borrow_mut().insert(link.reference.to_string());

        Some((url?.into(), "".into()))
    }
}

enum Scope {
    List {
        start: Option<u64>,
        bullets: Vec<Bullet>,
    },
    Quote(Vec<Item>),
    Table {
        alignment: Vec<Alignment>,
        columns: Vec<Column>,
        rows: Vec<Row>,
        current: Vec<Item>,
    },
}

/// Gives each finished piece with the place where its block starts.
struct Reader<'a> {
    markdown: &'a str,
    events: pulldown_cmark::OffsetIter<'a, Links>,
    ready: VecDeque<(Item, usize)>,
    /// The start of the outermost block being read, and how deep in it.
    block: (usize, usize),
    stack: Vec<Scope>,
    /// Quotes and lists begun beyond [`DEEPEST`].
    deeper: usize,
    spans: Vec<Span>,
    /// Each `<sup>`, `<sub>`, `<del>`, `<s>` or `<strike>` still open, and the
    /// first of its spans.
    open: Vec<(String, usize)>,
    /// Each `<ul>` or `<ol>` still open, and the next number of an `<ol>`.
    lists: Vec<Option<u64>>,
    heading: Option<HeadingLevel>,
    strong: usize,
    emphasis: usize,
    strikethrough: usize,
    link: Option<Uri>,
    image: Option<(Uri, String)>,
    code: Option<(Option<String>, String)>,
    html: Option<String>,
}

impl<'a> Reader<'a> {
    fn new(markdown: &'a str, links: Links) -> Self {
        Self {
            markdown,
            events: Parser::new_with_broken_link_callback(
                markdown,
                Options::ENABLE_TABLES
                    | Options::ENABLE_STRIKETHROUGH
                    | Options::ENABLE_TASKLISTS
                    | Options::ENABLE_MATH,
                Some(links),
            )
            .into_offset_iter(),
            ready: VecDeque::new(),
            block: (0, 0),
            stack: Vec::new(),
            deeper: 0,
            spans: Vec::new(),
            open: Vec::new(),
            lists: Vec::new(),
            heading: None,
            strong: 0,
            emphasis: 0,
            strikethrough: 0,
            link: None,
            image: None,
            code: None,
            html: None,
        }
    }

    fn read(&mut self, event: Event<'a>, source: Range<usize>) {
        if self.block.1 == 0 {
            // With the spaces before it, which mean something.
            let line = self.markdown[..source.start].rfind('\n');
            self.block.0 = line.map_or(0, |at| at + 1);
        }

        match event {
            Event::Start(tag) => {
                self.block.1 += 1;
                self.start(tag);
            }
            Event::End(tag) => {
                self.block.1 -= 1;
                self.end(tag);
            }
            Event::Text(text) => {
                if let Some((_, code)) = &mut self.code {
                    code.push_str(&text);
                } else {
                    self.write(&text);
                }
            }
            Event::Code(code) => self.spans.push(Span {
                text: code.into_string(),
                look: Look {
                    code: true,
                    ..self.look()
                },
            }),
            // The line has already ended when a `<br>` stands before it.
            Event::SoftBreak
                if self.spans.last().is_some_and(|last| {
                    !last.look.code && last.text.ends_with('\n')
                }) => {}
            Event::SoftBreak => self.write(" "),
            Event::HardBreak => self.write("\n"),
            Event::Html(html) => {
                if let Some(block) = &mut self.html {
                    block.push_str(&html);
                }
            }
            Event::InlineHtml(tag) if !is_html(&tag) => self.write(&tag),
            Event::InlineHtml(tag) => {
                match tag_name(&tag).to_ascii_lowercase().as_str() {
                    "br" => self.write("\n"),
                    name => self.read_tag(name, &tag),
                }
            }
            Event::DisplayMath(latex) => {
                let latex = latex.trim();
                if !latex.is_empty() {
                    self.finish_text();
                    self.produce(Item::DisplayMath(latex.to_owned()));
                }
            }
            Event::InlineMath(latex) => {
                if is_real_inline_math(self.markdown, &source, &latex) {
                    self.write_math(&latex);
                } else {
                    let markdown = self.markdown;
                    self.write(&markdown[source]);
                }
            }
            Event::Rule => {
                self.finish_text();
                self.produce(Item::Rule);
            }
            Event::TaskListMarker(done) => {
                if let Some(Scope::List { bullets, .. }) = self.stack.last_mut()
                    && let Some(bullet) = bullets.last_mut()
                    && let Bullet::Point { items } = bullet
                {
                    *bullet = Bullet::Task {
                        items: mem::take(items),
                        done,
                    };
                }
            }
            Event::FootnoteReference(_) => {}
        }
    }

    fn start(&mut self, tag: Tag<'a>) {
        // The words before a picture or a new block are not part of it.
        if matches!(
            tag,
            Tag::Image { .. }
                | Tag::Heading { .. }
                | Tag::List(_)
                | Tag::BlockQuote(_)
                | Tag::CodeBlock(_)
                | Tag::HtmlBlock
                | Tag::Table(_)
        ) {
            self.finish_text();
        }

        match tag {
            Tag::Heading { level, .. } => self.heading = Some(level),
            Tag::Strong => self.strong += 1,
            Tag::Emphasis => self.emphasis += 1,
            Tag::Strikethrough => self.strikethrough += 1,
            Tag::Link { dest_url, .. } => {
                self.link = Some(dest_url.into_string());
            }
            Tag::Image {
                dest_url, title, ..
            } => {
                self.image =
                    Some((dest_url.into_string(), title.into_string()));
            }
            Tag::List(start) => {
                self.enter(Scope::List {
                    start,
                    bullets: Vec::new(),
                });
            }
            Tag::Item => {
                if let Some(Scope::List { bullets, .. }) = self.stack.last_mut()
                {
                    bullets.push(Bullet::Point { items: Vec::new() });
                }
            }
            Tag::BlockQuote(_) => {
                self.enter(Scope::Quote(Vec::new()));
            }
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Fenced(language) => {
                        (!language.is_empty()).then(|| language.into_string())
                    }
                    CodeBlockKind::Indented => Some(String::new()),
                };
                self.code = Some((language, String::new()));
            }
            Tag::HtmlBlock => {
                self.html = Some(String::new());
            }
            Tag::Table(alignment) => {
                self.stack.push(Scope::Table {
                    columns: Vec::with_capacity(alignment.len()),
                    alignment,
                    current: Vec::new(),
                    rows: Vec::new(),
                });
            }
            Tag::TableHead => self.strong += 1,
            Tag::TableRow => {
                if let Some(Scope::Table { rows, .. }) = self.stack.last_mut() {
                    rows.push(Row { cells: Vec::new() });
                }
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Strong => self.strong -= 1,
            TagEnd::Emphasis => self.emphasis -= 1,
            TagEnd::Strikethrough => self.strikethrough -= 1,
            TagEnd::Link => self.link = None,
            TagEnd::Paragraph | TagEnd::Item => self.finish_text(),
            TagEnd::Heading(_) => {
                self.finish_text();
                self.heading = None;
            }
            TagEnd::Image => {
                self.show_unclosed();
                let alt = Text::new(mem::take(&mut self.spans));
                if let Some((url, title)) = self.image.take() {
                    self.produce(Item::Image { url, title, alt });
                }
            }
            TagEnd::CodeBlock => {
                if let Some((language, code)) = self.code.take() {
                    self.produce(Item::CodeBlock { language, code });
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html.take() {
                    self.read_html(&html);
                    self.finish_text();
                }
            }
            TagEnd::List(_) | TagEnd::BlockQuote(_) if self.deeper > 0 => {
                self.deeper -= 1;
            }
            TagEnd::List(_) | TagEnd::BlockQuote(_) | TagEnd::Table => {
                match self.stack.pop() {
                    Some(Scope::List { start, bullets }) => {
                        self.produce(Item::List { start, bullets });
                    }
                    Some(Scope::Quote(items)) => {
                        self.produce(Item::Quote(items));
                    }
                    Some(Scope::Table { columns, rows, .. }) => {
                        self.produce(Item::Table { columns, rows });
                    }
                    None => {}
                }
            }
            TagEnd::TableHead => self.strong -= 1,
            TagEnd::TableCell => {
                self.finish_text();
                if let Some(Scope::Table {
                    alignment,
                    columns,
                    rows,
                    current,
                }) = self.stack.last_mut()
                {
                    let cell = mem::take(current);
                    if let Some(alignment) = alignment.get(columns.len()) {
                        columns.push(Column {
                            header: cell,
                            alignment: *alignment,
                        });
                    } else if let Some(row) = rows.last_mut() {
                        row.cells.push(cell);
                    }
                }
            }
            _ => {}
        }
    }

    fn enter(&mut self, scope: Scope) {
        if self.stack.len() < DEEPEST {
            self.stack.push(scope);
        } else {
            self.deeper += 1;
        }
    }

    fn produce(&mut self, item: Item) {
        match self.stack.last_mut() {
            Some(Scope::List { bullets, .. }) => {
                if let Some(bullet) = bullets.last_mut() {
                    bullet.push(item);
                }
            }
            Some(Scope::Quote(items)) => items.push(item),
            Some(Scope::Table { current, .. }) => current.push(item),
            None => self.ready.push_back((item, self.block.0)),
        }
    }

    /// Writes the tags that nothing has closed before the spans they are for
    /// are taken.
    fn show_unclosed(&mut self) {
        for (name, start) in mem::take(&mut self.open).into_iter().rev() {
            // Never closed: the tag is as likely part of the words. What it
            // strikes out may be further down.
            if start < self.spans.len()
                || !matches!(name.as_str(), "sup" | "sub")
            {
                let tag = self.plain(format!("<{name}>"));
                self.spans.insert(start, tag);
            }
        }
    }

    /// Ends the paragraph or heading being read, without the spaces and line
    /// breaks a picture or a `<br>` leaves at either end.
    fn finish_text(&mut self) {
        const BLANK: [char; 2] = [' ', '\n'];
        self.show_unclosed();
        let mut spans = mem::take(&mut self.spans);
        let is_plain = |span: &Span| !span.look.code && !span.look.math;
        while let Some(first) = spans.first_mut().filter(|span| is_plain(span))
        {
            let blank =
                first.text.len() - first.text.trim_start_matches(BLANK).len();
            let _ = first.text.drain(..blank);
            if !first.text.is_empty() {
                break;
            }
            let _ = spans.remove(0);
        }
        while let Some(last) = spans.last_mut().filter(|span| is_plain(span)) {
            last.text.truncate(last.text.trim_end_matches(BLANK).len());
            if !last.text.is_empty() {
                break;
            }
            let _ = spans.pop();
        }
        if !spans.is_empty() {
            let text = Text::new(spans);
            self.produce(match self.heading {
                Some(level) => Item::Heading(level, text),
                None => Item::Paragraph(text),
            });
        }
    }

    fn look(&self) -> Look {
        Look {
            strong: self.strong > 0,
            emphasis: self.emphasis > 0,
            strikethrough: self.strikethrough > 0,
            code: false,
            math: false,
            small: false,
            mark: false,
            link: self.link.clone(),
        }
    }

    fn plain(&self, text: String) -> Span {
        Span {
            text,
            look: self.look(),
        }
    }

    fn write(&mut self, text: &str) {
        self.write_as(text, self.look());
    }

    fn write_as(&mut self, text: &str, look: Look) {
        if text.is_empty() {
            return;
        }
        // What a tag is for starts with a span of its own.
        let begins = self
            .open
            .last()
            .is_some_and(|(_, start)| *start == self.spans.len());
        match self.spans.last_mut() {
            Some(last) if last.look == look && !begins => {
                last.text.push_str(text);
            }
            _ => self.spans.push(Span {
                text: text.to_owned(),
                look,
            }),
        }
    }

    fn write_math(&mut self, latex: &str) {
        match convert_inline_latex(latex, 0) {
            Some(segments) if !segments.list.is_empty() => {
                for (text, style) in segments.list {
                    let look = self.look();
                    self.write_as(
                        &text,
                        Look {
                            emphasis: style.italic
                                || (look.emphasis && !style.small),
                            math: true,
                            small: style.small,
                            ..look
                        },
                    );
                }
            }
            _ => self.spans.push(Span {
                text: latex.trim().to_owned(),
                look: Look {
                    code: true,
                    ..self.look()
                },
            }),
        }
    }

    /// Reads the words in a block of HTML, a line for each line that has any.
    /// The tags, the comments and what a page hides are left out.
    fn read_html(&mut self, html: &str) {
        // The spaces and line ends since the last word.
        let mut gap = String::new();
        let mut rest = html;
        while let Some(at) = rest.find('<') {
            self.write_html(&rest[..at], &mut gap);
            rest = &rest[at..];

            let name = tag_name(rest).to_ascii_lowercase();
            let opening = !rest.starts_with("</");
            let tag = tag_end(rest);
            let end = if rest.starts_with("<!--") {
                rest.find("-->").map_or(rest.len(), |at| at + 3)
            } else if opening && matches!(name.as_str(), "script" | "style") {
                rest.match_indices("</")
                    .find(|(i, _)| {
                        tag_name(&rest[*i..]).eq_ignore_ascii_case(&name)
                    })
                    .map_or(rest.len(), |(i, _)| i)
            } else if rest.starts_with("<!") || rest.starts_with("<?") {
                rest.find('>').map_or(rest.len(), |at| at + 1)
            } else if let Some(tag) = tag
                && !name.is_empty()
                && is_html(&rest[..tag])
            {
                match name.as_str() {
                    "li" if opening => gap = self.list_mark(),
                    "ul" | "ol" => self.read_tag(&name, &rest[..tag]),
                    "br" | "p" | "div" | "li" | "tr" | "dt" | "dd"
                    | "summary" | "table" | "h1" | "h2" | "h3" | "h4"
                    | "h5" | "h6" => self.write_html("\n", &mut gap),
                    "td" | "th" if opening => self.write_html(" ", &mut gap),
                    "sup" | "sub" | "del" | "s" | "strike" | "img"
                    | "input" => {
                        // What stands before the words is not part of them.
                        if opening && !gap.is_empty() {
                            self.write(&mem::take(&mut gap));
                        }
                        self.read_tag(&name, &rest[..tag]);
                    }
                    _ => {}
                }
                tag
            } else {
                self.write_html("<", &mut gap);
                1
            };
            rest = &rest[end..];
        }
        self.write_html(rest, &mut gap);
    }

    /// Writes words from a block of HTML with the `gap` before them, and keeps
    /// the one after them for the next. A line has none at its ends.
    fn write_html(&mut self, words: &str, gap: &mut String) {
        let mut text = String::new();
        let last = self.spans.last();
        let mut begins =
            gap.is_empty() && last.is_none_or(|span| span.text.ends_with('\n'));
        for c in with_letters(words).chars() {
            if !c.is_whitespace() {
                text.push_str(&mem::take(gap));
                text.push(c);
                begins = false;
            } else if begins || gap.contains('\n') {
                // The line has no words yet.
            } else if c == '\n' {
                *gap = "\n".to_owned();
            } else {
                gap.push(c);
            }
        }
        self.write(&text);
    }

    /// Reads a tag that changes what the words mean, and no other.
    fn read_tag(&mut self, name: &str, tag: &str) {
        let opening = !tag.starts_with("</");
        match name {
            "sup" | "sub" | "del" | "s" | "strike" => {}
            "img" if opening => {
                let Some(url) = attribute(tag, "src") else {
                    return self.write(tag);
                };
                self.finish_text();
                let title = attribute(tag, "title").unwrap_or_default();
                let alt = attribute(tag, "alt").unwrap_or_default();
                let alt = Text::new(vec![self.plain(alt)]);
                return self.produce(Item::Image { url, title, alt });
            }
            "input" if opening => {
                let kind = attribute(tag, "type").unwrap_or_default();
                if kind.eq_ignore_ascii_case("checkbox") {
                    let done = attribute(tag, "checked").is_some();
                    let look = self.look();
                    self.write_as(
                        if done { "☑\u{2009}" } else { "☐\u{2009}" },
                        Look { mark: true, ..look },
                    );
                }
                return;
            }
            "ul" | "ol" if !opening => {
                let _ = self.lists.pop();
                return;
            }
            "ul" | "ol" => {
                let start = attribute(tag, "start")
                    .and_then(|start| start.parse().ok());
                // Letters have no number to show.
                let counts = name == "ol"
                    && attribute(tag, "type").is_none_or(|t| t == "1");
                return self.lists.push(counts.then(|| start.unwrap_or(1)));
            }
            "li" if opening => {
                let mark = self.list_mark();
                return self.write(&mark);
            }
            _ => return,
        }
        let strikes = !matches!(name, "sup" | "sub");
        if opening {
            if self.open.len() < DEEPEST_SHIFT {
                self.open.push((name.to_owned(), self.spans.len()));
            } else {
                self.write(tag);
            }
            return;
        }
        match self.open.pop_if(|(open, _)| open == name) {
            Some((_, start)) if strikes => {
                for span in &mut self.spans[start..] {
                    span.look.strikethrough = true;
                }
            }
            Some((_, start)) => self.shift(name == "sup", start),
            None if strikes => self.write(tag),
            None => {}
        }
    }

    /// A new line with what stands before the next item of the innermost list.
    fn list_mark(&mut self) -> String {
        let inset = "  ".repeat(self.lists.len().clamp(1, DEEPEST_SHIFT) - 1);
        let Some(Some(next)) = self.lists.last_mut() else {
            return format!("\n{inset}• ");
        };
        let number = *next;
        *next = number.saturating_add(1);
        format!("\n{inset}{number}. ")
    }

    /// Ends what a `<sup>` before the span at `start` raises or a `<sub>`
    /// lowers.
    fn shift(&mut self, raised: bool, start: usize) {
        let small: Option<Vec<Span>> = self.spans[start..]
            .iter()
            .map(|span| Some(span.with_letters(shifted(&span.text, raised)?)))
            .collect::<Option<Vec<_>>>()
            .map(|spans| spans.concat());
        // `pK<sub>b</sub>` as a formula writes it, whose `b` is only smaller.
        let small = small.or_else(|| {
            let lower = |c| (c, Some(SMALL));
            let spans = self.spans[start..].iter();
            let spans = spans.flat_map(|s| {
                s.with_letters(s.text.chars().map(lower).collect())
            });
            (!raised).then(|| spans.collect())
        });
        let before = self.spans[..start]
            .last()
            .map_or("", |span| span.text.as_str());
        let words: String = self.spans[start..]
            .iter()
            .map(|s| s.text.as_str())
            .collect();
        let is_line = is_small_print(before, &words);
        if let Some(small) = small {
            self.spans.truncate(start);
            self.spans.extend(small);
        } else if !is_line {
            let open = self.plain("^(".to_owned());
            self.spans.insert(start, open);
            self.write(")");
        }
    }
}

impl Iterator for Reader<'_> {
    type Item = (Item, usize);

    fn next(&mut self) -> Option<Self::Item> {
        while self.ready.is_empty() {
            let (event, source) = self.events.next()?;
            self.read(event, source);
        }
        self.ready.pop_front()
    }
}

/// The name in an HTML tag such as `<br/>` or `</p>`, empty for anything else.
fn tag_name(tag: &str) -> &str {
    let tag = tag.trim_start_matches('<');
    let tag = tag.strip_prefix('/').unwrap_or(tag);
    if !tag.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return "";
    }
    let end = tag.find(|c: char| !c.is_ascii_alphanumeric());
    &tag[..end.unwrap_or(tag.len())]
}

/// Where the tag that `html` begins with ends. A quoted value can hold any
/// letter. `None` when it is no tag, such as the `<` in `a < b`.
fn tag_end(html: &str) -> Option<usize> {
    let mut quote = None;
    let mut before = ' ';
    for (at, c) in html.char_indices().skip(1) {
        match (quote, c) {
            (Some(open), _) if open == c => quote = None,
            (Some(_), _) => {}
            (None, '>') => return Some(at + 1),
            (None, '<') => return None,
            (None, '"' | '\'') if before == '=' => quote = Some(c),
            _ => {}
        }
        if !c.is_whitespace() {
            before = c;
        }
    }
    // The quote never ended, so it is a letter like any other.
    let at = 1 + html[1..].find(['<', '>'])?;
    html[at..].starts_with('>').then_some(at + 1)
}

/// What an opening tag gives for `name`, which is empty for a bare `checked`.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag[1 + tag_name(tag).len()..].trim_end_matches(['>', '/']);
    while !rest.is_empty() {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let end = rest.find(|c: char| c.is_whitespace() || c == '=');
        let (found, after) = rest.split_at(end.unwrap_or(rest.len()));
        rest = after.trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            (value, rest) = match after.strip_prefix(['"', '\'']) {
                Some(quoted) => quoted.split_once(&after[..1])?,
                None => after.split_at(
                    after.find(char::is_whitespace).unwrap_or(after.len()),
                ),
            };
        }
        if found.eq_ignore_ascii_case(name) {
            return Some(with_letters(value));
        }
    }
    None
}

/// Whether a tag inside the words is HTML, which is not shown. `x<y and y>z`
/// has the form of a tag too, and there the words are what was meant.
fn is_html(tag: &str) -> bool {
    let name = tag_name(tag).to_ascii_lowercase();
    let is_in = |names: &str| names.split(' ').any(|known| known == name);
    let closes = tag.starts_with("</");
    let rest = tag.get(1 + usize::from(closes) + name.len()..);
    let rest = rest.unwrap_or("");
    if name.is_empty() || rest.starts_with(':') {
        return true;
    }
    if closes {
        return is_in(HTML) || is_in(SVG);
    }
    is_in(HTML) && (name.len() > 1 || has_only_values(rest))
        || is_in(SVG) && rest.contains('=')
}

/// Whether what follows the name in a tag is nothing but `name=value` and
/// words that HTML knows without a value.
fn has_only_values(attributes: &str) -> bool {
    let mut bare = String::new();
    let mut quote = None;
    for c in attributes.trim_end_matches(['>', '/']).chars() {
        match quote {
            Some(open) if open == c => quote = None,
            Some(_) => {}
            None if matches!(c, '"' | '\'') => {
                quote = Some(c);
                bare.push('v');
            }
            None if c == '=' => bare.push_str(" = "),
            None => bare.push(c),
        }
    }
    let mut words = bare.split_whitespace().peekable();
    while let Some(name) = words.next() {
        let whole = match words.next_if_eq(&"=") {
            Some(_) => {
                name != "=" && words.next().is_some_and(|value| value != "=")
            }
            None => ["download", "hidden", "href", "id", "name"]
                .iter()
                .any(|known| name.eq_ignore_ascii_case(known)),
        };
        if !whole {
            return false;
        }
    }
    true
}

const HTML: &str = "\
    a abbr acronym address article aside audio b base bdi bdo big blink blockquote body br \
    button canvas caption center cite code col colgroup data datalist dd del details dfn dialog \
    dir div dl dt em embed fieldset figcaption figure font footer form frame frameset h1 h2 h3 \
    h4 h5 h6 head header hgroup hr html i iframe img input ins kbd label legend li link main map \
    mark marquee menu meta meter nav nobr noscript object ol optgroup option output p param \
    picture pre progress q rp rt ruby s samp script search section select slot small source span \
    strike strong style sub summary sup svg table tbody td template textarea tfoot th thead time \
    title tr track tt u ul var video wbr math mfrac mi mn mo mover mrow mspace msqrt mstyle msub \
    msubsup msup mtable mtd mtext mtr munder munderover semantics annotation";

/// Parts of a drawing, which are words to fill in as well: `<path>`.
const SVG: &str = "\
    g path rect circle ellipse line polyline polygon text tspan textpath defs use symbol marker \
    mask pattern clippath lineargradient radialgradient stop filter image foreignobject desc \
    animate animatetransform";

/// The words with the letters that HTML writes as names.
fn with_letters(words: &str) -> String {
    let mut text = words.to_owned();
    for (name, letter) in [
        ("&nbsp;", " "),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&amp;", "&"),
    ] {
        text = text.replace(name, letter);
    }
    text
}

/// Whether the words of a `<sup>` or `<sub>` are a line set small and not the
/// power or index of what stands `before` them.
fn is_small_print(before: &str, words: &str) -> bool {
    words.trim().contains(char::is_whitespace)
        && before.chars().next_back().is_none_or(char::is_whitespace)
}

/// The words of a `<sup>` or `<sub>` in small letters, unless one has none.
/// The letters come in the font of the formulas, the digits in the text's own.
fn shifted(
    words: &str,
    raised: bool,
) -> Option<Vec<(char, Option<MathStyle>)>> {
    words
        .chars()
        .map(|c| match c {
            ' ' | '\n' | ',' | '.' | '[' | ']' | '–' => Some((c, None)),
            '*' | '†' | '‡' | '′' | '°' | '®' | '™' if raised => {
                Some((c, None))
            }
            _ => {
                let style = c.is_ascii_alphabetic().then_some(UPRIGHT);
                let small = if raised {
                    superscript_char(c)
                } else {
                    subscript_digit_char(c).or_else(|| subscript_letter(c))
                };
                Some((small?, style))
            }
        })
        .collect()
}

/// Conservative guard that distinguishes genuine inline LaTeX math from
/// everyday dollar amounts (`$5 and $10`, `$5–$10`, `US$5`) and shell
/// variables (`$HOME and $PATH`).
fn is_real_inline_math(
    markdown: &str,
    source: &Range<usize>,
    content: &str,
) -> bool {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return false;
    }
    let bytes = markdown.as_bytes();
    // Opening `$` immediately preceded by a letter/digit (e.g. `US$5`).
    if source.start > 0 && bytes[source.start - 1].is_ascii_alphanumeric() {
        return false;
    }
    // Closing `$` immediately followed by a digit (e.g. `$5–$10`, `$5.00/$10.00`).
    if bytes.get(source.end).is_some_and(u8::is_ascii_digit) {
        return false;
    }
    // Purely numeric/punctuation content (e.g. `$5$`, `$1,200.00$`).
    if trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | ' '))
    {
        return false;
    }
    let has_math_cue = trimmed.chars().any(|c| {
        matches!(
            c,
            '\\' | '^' | '_' | '=' | '+' | '*' | '<' | '>' | '{' | '}' | '|'
        )
    });
    if !has_math_cue {
        // Currency phrases like `$5 and $10` or `$5–$10`.
        if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return false;
        }
        // Env-var phrases like `$HOME and $PATH` (multi-word prose without operators).
        if trimmed.contains(char::is_whitespace) {
            return false;
        }
    }
    true
}

fn superscript_char(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        'a' => 'ᵃ',
        'b' => 'ᵇ',
        'c' => 'ᶜ',
        'd' => 'ᵈ',
        'e' => 'ᵉ',
        'f' => 'ᶠ',
        'g' => 'ᵍ',
        'h' => 'ʰ',
        'j' => 'ʲ',
        'k' => 'ᵏ',
        'l' => 'ˡ',
        'm' => 'ᵐ',
        'o' => 'ᵒ',
        'p' => 'ᵖ',
        'r' => 'ʳ',
        's' => 'ˢ',
        't' => 'ᵗ',
        'u' => 'ᵘ',
        'v' => 'ᵛ',
        'w' => 'ʷ',
        'x' => 'ˣ',
        'y' => 'ʸ',
        'z' => 'ᶻ',
        '−' => '⁻',
        '∘' | '°' => '°',
        '\'' | '′' => '′',
        '*' | '†' | '‡' | ' ' | '\u{2009}' => ch,
        _ => return None,
    })
}

fn subscript_digit_char(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' | '−' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        _ => return None,
    })
}

fn latex_symbol(cmd: &str) -> Option<(&'static str, bool)> {
    // Returns (unicode_text, is_italic_variable)
    Some(match cmd {
        // Lowercase Greek (italic in TeX)
        "alpha" => ("α", true),
        "beta" => ("β", true),
        "gamma" => ("γ", true),
        "delta" => ("δ", true),
        "epsilon" | "varepsilon" => ("ε", true),
        "zeta" => ("ζ", true),
        "eta" => ("η", true),
        "theta" | "vartheta" => ("θ", true),
        "iota" => ("ι", true),
        "kappa" => ("κ", true),
        "lambda" => ("λ", true),
        "mu" => ("μ", true),
        "nu" => ("ν", true),
        "xi" => ("ξ", true),
        "pi" | "varpi" => ("π", true),
        "rho" | "varrho" => ("ρ", true),
        "sigma" | "varsigma" => ("σ", true),
        "tau" => ("τ", true),
        "upsilon" => ("υ", true),
        "phi" | "varphi" => ("φ", true),
        "chi" => ("χ", true),
        "psi" => ("ψ", true),
        "omega" => ("ω", true),
        // Uppercase Greek (upright in TeX)
        "Gamma" => ("Γ", false),
        "Delta" => ("Δ", false),
        "Theta" => ("Θ", false),
        "Lambda" => ("Λ", false),
        "Xi" => ("Ξ", false),
        "Pi" => ("Π", false),
        "Sigma" => ("Σ", false),
        "Upsilon" => ("Υ", false),
        "Phi" => ("Φ", false),
        "Psi" => ("Ψ", false),
        "Omega" => ("Ω", false),
        // Relations, operators & symbols
        "le" | "leq" => (" ≤ ", false),
        "ge" | "geq" => (" ≥ ", false),
        "ne" | "neq" => (" ≠ ", false),
        "approx" => (" ≈ ", false),
        "equiv" => (" ≡ ", false),
        "sim" => (" ∼ ", false),
        "times" => (" × ", false),
        "cdot" => (" · ", false),
        "div" => (" ÷ ", false),
        "pm" => (" ± ", false),
        "mp" => (" ∓ ", false),
        "to" | "rightarrow" => (" → ", false),
        "leftarrow" => (" ← ", false),
        "leftrightarrow" => (" ↔ ", false),
        "Rightarrow" | "implies" => (" ⇒ ", false),
        "Leftarrow" => (" ⇐ ", false),
        "Leftrightarrow" | "iff" => (" ⇔ ", false),
        "mapsto" => (" ↦ ", false),
        "infty" => ("∞", false),
        "sum" => ("∑", false),
        "prod" => ("∏", false),
        "int" => ("∫", false),
        "partial" => ("∂", false),
        "nabla" => ("∇", false),
        "in" => (" ∈ ", false),
        "notin" => (" ∉ ", false),
        "subset" => (" ⊂ ", false),
        "subseteq" => (" ⊆ ", false),
        "supset" => (" ⊃ ", false),
        "supseteq" => (" ⊇ ", false),
        "cup" => (" ∪ ", false),
        "cap" => (" ∩ ", false),
        "forall" => ("∀", false),
        "exists" => ("∃", false),
        "neg" | "lnot" => ("¬", false),
        "land" | "wedge" => (" ∧ ", false),
        "lor" | "vee" => (" ∨ ", false),
        "circ" => ("∘", false),
        "degree" => ("°", false),
        "ast" => ("*", false),
        "dagger" => ("†", false),
        "ddagger" => ("‡", false),
        "prime" => ("′", false),
        "dots" | "ldots" => ("…", false),
        "cdots" => ("⋯", false),
        "ell" => ("ℓ", true),
        "hbar" => ("ℏ", false),
        "emptyset" | "varnothing" => ("∅", false),
        "propto" => (" ∝ ", false),
        // Upright functions
        "sin" => ("sin", false),
        "cos" => ("cos", false),
        "tan" => ("tan", false),
        "cot" => ("cot", false),
        "sec" => ("sec", false),
        "csc" => ("csc", false),
        "arcsin" => ("arcsin", false),
        "arccos" => ("arccos", false),
        "arctan" => ("arctan", false),
        "sinh" => ("sinh", false),
        "cosh" => ("cosh", false),
        "tanh" => ("tanh", false),
        "log" => ("log", false),
        "ln" => ("ln", false),
        "exp" => ("exp", false),
        "lim" => ("lim", false),
        "max" => ("max", false),
        "min" => ("min", false),
        "sup" => ("sup", false),
        "inf" => ("inf", false),
        "det" => ("det", false),
        "dim" => ("dim", false),
        "gcd" => ("gcd", false),
        "mod" | "bmod" | "pmod" => (" mod ", false),
        // Spacing & sizing no-ops
        "left" | "right" | "big" | "Big" | "bigg" | "Bigg" => ("", false),
        "," | ";" | ":" | "!" | "quad" | "qquad" => (" ", false),
        _ => return None,
    })
}

fn read_brace_group(chars: &[char], idx: &mut usize) -> Option<String> {
    while *idx < chars.len() && chars[*idx].is_whitespace() {
        *idx += 1;
    }
    if *idx >= chars.len() {
        return None;
    }
    if chars[*idx] == '{' {
        *idx += 1;
        let mut depth = 1usize;
        let mut out = String::new();
        while *idx < chars.len() {
            let c = chars[*idx];
            *idx += 1;
            if c == '{' {
                depth += 1;
                out.push(c);
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return Some(out);
                }
                out.push(c);
            } else {
                out.push(c);
            }
        }
        None
    } else {
        // One character, or one command such as `\circ`.
        let start = *idx;
        *idx += 1;
        if chars[start] == '\\' {
            while chars.get(*idx).is_some_and(char::is_ascii_alphabetic) {
                *idx += 1;
            }
        }
        Some(chars[start..*idx].iter().collect())
    }
}

const THIN_SPACE: &str = "\u{2009}";

/// A whole number or a single letter: a part of a fraction that cannot be
/// taken for more or less than it is.
fn is_one(part: &str) -> bool {
    let mut chars = part.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) => only.is_alphanumeric(),
        (Some(_), _) => part.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    }
}

/// Whether a power or an index follows, as `^2` or as a letter that is
/// already raised: `\text{²}`.
fn has_power(rest: &[char]) -> bool {
    let start = rest.iter().take_while(|c| c.is_whitespace()).count();
    match &rest[start..] {
        ['^' | '_', ..] => true,
        ['\\', 't', 'e', 'x', 't', '{', raised, ..] => {
            !raised.is_ascii() || *raised == '*'
        }
        _ => false,
    }
}

/// The raised `n` of `\sqrt[n]{x}`, empty for a square root.
fn read_root_index(chars: &[char], idx: &mut usize) -> Option<String> {
    let start = *idx
        + chars[*idx..]
            .iter()
            .take_while(|c| c.is_whitespace())
            .count();
    if chars.get(start) != Some(&'[') {
        return Some(String::new());
    }
    let end = start + chars[start..].iter().position(|c| *c == ']')?;
    *idx = end + 1;
    chars[start + 1..end]
        .iter()
        .map(|c| superscript_char(*c))
        .collect()
}

/// Letters that have a lowered form of their own.
fn subscript_letter(ch: char) -> Option<char> {
    Some(match ch {
        'i' => 'ᵢ',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'o' => 'ₒ',
        'x' => 'ₓ',
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MathStyle {
    italic: bool,
    small: bool,
}

const UPRIGHT: MathStyle = MathStyle {
    italic: false,
    small: false,
};

const ITALIC: MathStyle = MathStyle {
    italic: true,
    small: false,
};

/// A subscript in letters that have no lowered form.
const SMALL: MathStyle = MathStyle {
    italic: false,
    small: true,
};

#[derive(Default)]
struct Segments {
    list: Vec<(String, MathStyle)>,
    /// Whether the last letter ends a fraction or root that what follows
    /// would seem to belong to.
    apart: bool,
}

impl Segments {
    fn push(&mut self, text: &str, style: MathStyle) {
        if text.is_empty() {
            return;
        }
        let joins =
            |c: char| c.is_alphanumeric() || matches!(c, '(' | '[' | '√');
        if mem::take(&mut self.apart) && text.starts_with(joins) {
            self.join(THIN_SPACE, UPRIGHT);
        }
        self.join(text, style);
    }

    fn join(&mut self, text: &str, style: MathStyle) {
        match self.list.last_mut() {
            Some((last, last_style)) if *last_style == style => {
                last.push_str(text);
            }
            _ => self.list.push((text.to_owned(), style)),
        }
    }

    fn extend(&mut self, other: Self) {
        for (text, style) in other.list {
            self.push(&text, style);
        }
    }

    fn last(&self) -> char {
        let last = self.list.last();
        last.and_then(|(text, _)| text.chars().last())
            .unwrap_or(' ')
    }

    fn plain(&self) -> String {
        self.list.iter().map(|(text, _)| text.as_str()).collect()
    }
}

/// Writes simple inline LaTeX in ordinary characters. `None` for what they
/// cannot show, so the reader gets the formula itself, as code.
fn convert_inline_latex(src: &str, depth: usize) -> Option<Segments> {
    if depth > 8
        || src.contains("\\begin")
        || src.contains("\\overset")
        || src.contains("\\underset")
    {
        return None;
    }
    let chars: Vec<char> = src.trim().chars().collect();
    let mut out = Segments::default();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '\\' => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    i += 1;
                }
                if start == i {
                    let symbol = *chars.get(i)?;
                    i += 1;
                    match symbol {
                        ',' | ';' | ':' | ' ' => {
                            out.push(THIN_SPACE, UPRIGHT);
                        }
                        '!' => {}
                        '{' | '}' | '%' | '$' | '_' | '#' => {
                            out.push(&symbol.to_string(), UPRIGHT);
                        }
                        _ => return None,
                    }
                    continue;
                }
                let command: String = chars[start..i].iter().collect();
                let group = |i: &mut usize| read_brace_group(&chars, i);
                match command.as_str() {
                    "frac" => {
                        let above = group(&mut i)?;
                        let below = group(&mut i)?;
                        if above.contains("\\frac") || below.contains("\\frac")
                        {
                            return None;
                        }
                        let above = convert_inline_latex(&above, depth + 1)?;
                        let below = convert_inline_latex(&below, depth + 1)?;
                        let before = out.last();
                        let follows = before.is_alphanumeric() || before == ')';
                        let plain = above.plain();
                        let top = plain.strip_prefix('−').filter(|_| !follows);
                        let short = is_one(top.unwrap_or(&plain))
                            && is_one(&below.plain());
                        let (open, slash, close) = if short {
                            ("", "⁄", "")
                        } else {
                            ("(", ")/(", ")")
                        };
                        let power = has_power(&chars[i..]);
                        if power {
                            out.push("(", UPRIGHT);
                        } else if short && follows {
                            out.push(THIN_SPACE, UPRIGHT);
                        }
                        out.push(open, UPRIGHT);
                        out.extend(above);
                        out.push(slash, UPRIGHT);
                        out.extend(below);
                        out.push(close, UPRIGHT);
                        if power {
                            out.push(")", UPRIGHT);
                        }
                        out.apart = short && !power;
                    }
                    "sqrt" => {
                        let index = read_root_index(&chars, &mut i)?;
                        let inner = group(&mut i)?;
                        let inner = convert_inline_latex(&inner, depth + 1)?;
                        let short = inner.plain().chars().count() <= 1;
                        let power = has_power(&chars[i..]);
                        if power {
                            out.push("(", UPRIGHT);
                        }
                        if !index.is_empty() && out.last().is_alphanumeric() {
                            out.push(THIN_SPACE, UPRIGHT);
                        }
                        out.push(&index, UPRIGHT);
                        out.push(if short { "√" } else { "√(" }, UPRIGHT);
                        out.extend(inner);
                        out.push(if short { "" } else { ")" }, UPRIGHT);
                        if power {
                            out.push(")", UPRIGHT);
                        }
                        out.apart = short && !power;
                    }
                    "mathbb" => {
                        for ch in group(&mut i)?.chars() {
                            out.push(
                                match ch {
                                    'R' => "ℝ",
                                    'N' => "ℕ",
                                    'Z' => "ℤ",
                                    'Q' => "ℚ",
                                    'C' => "ℂ",
                                    'P' => "ℙ",
                                    'E' => "𝔼",
                                    _ => return None,
                                },
                                UPRIGHT,
                            );
                        }
                    }
                    "text" | "mathrm" | "operatorname" => {
                        out.push(&group(&mut i)?, UPRIGHT);
                    }
                    _ => {
                        let (text, italic) = latex_symbol(&command)?;
                        out.push(text, if italic { ITALIC } else { UPRIGHT });
                    }
                }
            }
            '^' | '_' => {
                let group = read_brace_group(&chars, &mut i)?;
                let inner = convert_inline_latex(&group, depth + 1)?;
                let plain = inner.plain();
                if c == '^' {
                    let raised: Option<String> =
                        plain.chars().map(superscript_char).collect();
                    match raised {
                        Some(raised) if !raised.is_empty() => {
                            out.push(&raised, UPRIGHT);
                        }
                        _ => {
                            out.push("^(", UPRIGHT);
                            out.extend(inner);
                            out.push(")", UPRIGHT);
                        }
                    }
                } else {
                    let lowered: Option<String> = plain
                        .chars()
                        .map(|ch| {
                            subscript_digit_char(ch)
                                .or_else(|| subscript_letter(ch))
                        })
                        .collect();
                    match lowered {
                        Some(lowered) if !lowered.is_empty() => {
                            out.push(&lowered, UPRIGHT);
                        }
                        _ => {
                            for (text, style) in inner.list {
                                out.push(
                                    &text,
                                    MathStyle {
                                        small: true,
                                        ..style
                                    },
                                );
                            }
                        }
                    }
                }
            }
            '{' | '}' => {}
            '-' => out.push("−", UPRIGHT),
            _ if c.is_ascii_alphabetic() => out.push(&c.to_string(), ITALIC),
            _ => out.push(&c.to_string(), UPRIGHT),
        }
    }
    Some(out)
}

/// The sizes and spacing a document is shown with.
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    /// The size of ordinary text.
    pub text_size: Pixels,
    /// The size of a level 1 heading.
    pub h1_size: Pixels,
    /// The size of a level 2 heading.
    pub h2_size: Pixels,
    /// The size of a level 3 heading.
    pub h3_size: Pixels,
    /// The size of a level 4 heading.
    pub h4_size: Pixels,
    /// The size of a level 5 heading.
    pub h5_size: Pixels,
    /// The size of a level 6 heading.
    pub h6_size: Pixels,
    /// The text size used in code blocks.
    pub code_size: Pixels,
    /// The space between pieces.
    pub spacing: Pixels,
    /// The fonts and colors.
    pub style: Style,
}

impl Settings {
    /// Fits the headings, code and spacing to the given size of ordinary
    /// text.
    pub fn with_text_size(text_size: impl Into<Pixels>, style: Style) -> Self {
        let text_size = text_size.into();

        Self {
            text_size,
            h1_size: text_size * 2.0,
            h2_size: text_size * 1.75,
            h3_size: text_size * 1.5,
            h4_size: text_size * 1.25,
            h5_size: text_size,
            h6_size: text_size,
            code_size: text_size * 0.75,
            spacing: text_size * 0.875,
            style,
        }
    }
}

/// The fonts and colors of a document.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The [`Font`] of ordinary text.
    pub font: Font,
    /// The [`Highlight`] behind code in a line of text.
    pub inline_code_highlight: Highlight,
    /// The [`Padding`] of that highlight.
    pub inline_code_padding: Padding,
    /// The [`Color`] of code in a line of text.
    pub inline_code_color: Color,
    /// The [`Font`] of code in a line of text.
    pub inline_code_font: Font,
    /// The [`Font`] of code blocks.
    pub code_block_font: Font,
    /// The [`Color`] of links.
    pub link_color: Color,
    /// The size of subscripts such as the letters of `k_{cat}`.
    pub subscript_size: Pixels,
}

impl From<&Theme> for Style {
    fn from(theme: &Theme) -> Self {
        Self {
            font: Font::default(),
            inline_code_padding: padding::left(1).right(1),
            inline_code_highlight: Highlight {
                background: color!(0x111111).into(),
                border: border::rounded(4),
            },
            inline_code_color: Color::WHITE,
            inline_code_font: Font::MONOSPACE,
            code_block_font: Font::MONOSPACE,
            link_color: theme.palette().primary,
            subscript_size: Pixels(11.0),
        }
    }
}

/// Shows a document. The message is the address of a link pressed in it.
pub fn view<'a>(
    items: impl IntoIterator<Item = &'a Item>,
    settings: Settings,
) -> Element<'a, Uri> {
    view_with(items, settings, &DefaultViewer)
}

/// Shows a document the way the given [`Viewer`] shows its pieces.
pub fn view_with<'a, Message: 'a>(
    items: impl IntoIterator<Item = &'a Item>,
    settings: Settings,
    viewer: &impl Viewer<'a, Message>,
) -> Element<'a, Message> {
    let blocks = items
        .into_iter()
        .enumerate()
        .map(|(i, item_)| item(viewer, settings, item_, i));

    column(blocks).spacing(settings.spacing).into()
}

/// Shows one piece, the `index`th beside the others.
pub fn item<'a, Message: 'a>(
    viewer: &impl Viewer<'a, Message>,
    settings: Settings,
    item: &'a Item,
    index: usize,
) -> Element<'a, Message> {
    match item {
        Item::Image { url, title, alt } => {
            viewer.image(settings, url, title, alt)
        }
        Item::Heading(level, text) => {
            viewer.heading(settings, level, text, index)
        }
        Item::Paragraph(text) => viewer.paragraph(settings, text),
        Item::CodeBlock { language, code } => {
            viewer.code_block(settings, language.as_deref(), code)
        }
        Item::List {
            start: None,
            bullets,
        } => viewer.unordered_list(settings, bullets),
        Item::List {
            start: Some(start),
            bullets,
        } => viewer.ordered_list(settings, *start, bullets),
        Item::Quote(quote) => viewer.quote(settings, quote),
        Item::Rule => viewer.rule(settings),
        Item::Table { columns, rows } => viewer.table(settings, columns, rows),
        Item::DisplayMath(source) => viewer.display_math(settings, source),
    }
}

/// Shows the pieces inside another one, such as a quote or a table's cell.
pub fn items<'a, Message: 'a>(
    viewer: &impl Viewer<'a, Message>,
    settings: Settings,
    items: &'a [Item],
) -> Element<'a, Message> {
    view_with(items, settings, viewer)
}

/// How each kind of [`Item`] looks.
pub trait Viewer<'a, Message: 'a>
where
    Self: Sized + 'a,
{
    /// The message for a link that was pressed.
    fn on_link_click(url: Uri) -> Message;

    /// Shows the words that describe a picture.
    fn image(
        &self,
        settings: Settings,
        _url: &'a Uri,
        _title: &'a str,
        alt: &Text,
    ) -> Element<'a, Message> {
        container(
            rich_text(alt.spans(settings.style))
                .on_link_click(Self::on_link_click),
        )
        .padding(settings.spacing.0)
        .style(container::dark)
        .into()
    }

    /// Shows a heading.
    fn heading(
        &self,
        settings: Settings,
        level: &'a HeadingLevel,
        text: &'a Text,
        index: usize,
    ) -> Element<'a, Message> {
        container(
            rich_text(text.spans(settings.style))
                .on_link_click(Self::on_link_click)
                .size(match level {
                    HeadingLevel::H1 => settings.h1_size,
                    HeadingLevel::H2 => settings.h2_size,
                    HeadingLevel::H3 => settings.h3_size,
                    HeadingLevel::H4 => settings.h4_size,
                    HeadingLevel::H5 => settings.h5_size,
                    HeadingLevel::H6 => settings.h6_size,
                }),
        )
        .padding(padding::top(if index > 0 {
            settings.text_size / 2.0
        } else {
            Pixels::ZERO
        }))
        .into()
    }

    /// Shows a paragraph.
    fn paragraph(
        &self,
        settings: Settings,
        text: &Text,
    ) -> Element<'a, Message> {
        rich_text(text.spans(settings.style))
            .size(settings.text_size)
            .on_link_click(Self::on_link_click)
            .into()
    }

    /// Shows a code block, which scrolls sideways.
    fn code_block(
        &self,
        settings: Settings,
        _language: Option<&'a str>,
        code: &'a str,
    ) -> Element<'a, Message> {
        container(
            scrollable(
                container(
                    text(code.strip_suffix('\n').unwrap_or(code))
                        .font(settings.style.code_block_font)
                        .size(settings.code_size),
                )
                .padding(settings.code_size),
            )
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default()
                    .width(settings.code_size / 2)
                    .scroller_width(settings.code_size / 2),
            )),
        )
        .width(Length::Fill)
        .padding(settings.code_size / 4)
        .style(container::dark)
        .into()
    }

    /// Shows a list of points or tasks.
    fn unordered_list(
        &self,
        settings: Settings,
        bullets: &'a [Bullet],
    ) -> Element<'a, Message> {
        column(bullets.iter().map(|bullet| {
            let mark: Element<'a, Message> = match bullet {
                Bullet::Point { .. } => {
                    text("•").size(settings.text_size).into()
                }
                Bullet::Task { done, .. } => task_box(settings, *done),
            };
            row![mark, items(self, tighter(settings), bullet.items())]
                .spacing(settings.spacing)
                .into()
        }))
        .spacing(settings.spacing * 0.75)
        .padding([0.0, settings.spacing.0])
        .into()
    }

    /// Shows a numbered list.
    fn ordered_list(
        &self,
        settings: Settings,
        start: u64,
        bullets: &'a [Bullet],
    ) -> Element<'a, Message> {
        let last = start.saturating_add(bullets.len() as u64);
        let digits = (last.max(1) as f32).log10().ceil();

        column(bullets.iter().zip(start..).map(|(bullet, number)| {
            let words = items(self, tighter(settings), bullet.items());
            row![
                text(format!("{number}."))
                    .size(settings.text_size)
                    .align_x(alignment::Horizontal::Right)
                    .width(settings.text_size * ((digits / 2.0).ceil() + 1.0)),
                match bullet {
                    Bullet::Point { .. } => words,
                    Bullet::Task { done, .. } =>
                        row![task_box(settings, *done), words]
                            .spacing(settings.spacing)
                            .into(),
                }
            ]
            .spacing(settings.spacing)
            .into()
        }))
        .spacing(settings.spacing * 0.75)
        .into()
    }

    /// Shows a quote.
    fn quote(
        &self,
        settings: Settings,
        contents: &'a [Item],
    ) -> Element<'a, Message> {
        row![rule::vertical(4), items(self, settings, contents)]
            .height(Length::Shrink)
            .spacing(settings.spacing.0)
            .into()
    }

    /// Shows a display math equation (`$$…$$`).
    fn display_math(
        &self,
        settings: Settings,
        source: &'a str,
    ) -> Element<'a, Message> {
        container(
            text(source)
                .font(settings.style.code_block_font)
                .size(settings.text_size),
        )
        .width(Length::Fill)
        .align_x(alignment::Horizontal::Center)
        .padding(settings.spacing.0)
        .into()
    }

    /// Shows a line across the page.
    fn rule(&self, _settings: Settings) -> Element<'a, Message> {
        rule::horizontal(2).into()
    }

    /// Shows a table, which scrolls sideways.
    fn table(
        &self,
        settings: Settings,
        columns: &'a [Column],
        rows: &'a [Row],
    ) -> Element<'a, Message> {
        use crate::table;

        let table = table(
            columns.iter().enumerate().map(move |(i, column)| {
                table::column(
                    items(self, settings, &column.header),
                    move |row: &'a Row| match row.cells.get(i) {
                        Some(cell) => items(self, settings, cell),
                        None => text("").into(),
                    },
                )
                .align_x(match column.alignment {
                    Alignment::None | Alignment::Left => {
                        alignment::Horizontal::Left
                    }
                    Alignment::Center => alignment::Horizontal::Center,
                    Alignment::Right => alignment::Horizontal::Right,
                })
            }),
            rows,
        )
        .padding_x(settings.spacing.0)
        .padding_y(settings.spacing.0 / 2.0)
        .separator_x(0);

        scrollable(table)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default(),
            ))
            .spacing(settings.spacing.0 / 2.0)
            .into()
    }
}

fn task_box<'a, Message: 'a>(
    settings: Settings,
    done: bool,
) -> Element<'a, Message> {
    container(checkbox(done).size(settings.text_size))
        .center_y(text::LineHeight::default().to_absolute(settings.text_size))
        .into()
}

fn tighter(settings: Settings) -> Settings {
    Settings {
        spacing: settings.spacing * 0.6,
        ..settings
    }
}

struct DefaultViewer;

impl<'a> Viewer<'a, Uri> for DefaultViewer {
    fn on_link_click(url: Uri) -> Uri {
        url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_words_around_hidden_html() {
        assert_eq!(
            words(
                "<scripture title='a>b'>one</scripture><STYLE>x</style><styleguide>two</styleguide>"
            ),
            "onetwo"
        );
    }

    fn shown(items: &[Item]) -> String {
        let mut out = String::new();
        for item in items {
            out += &match item {
                Item::Paragraph(text) | Item::Heading(_, text) => {
                    text.plain_text()
                }
                Item::CodeBlock { code, .. } => format!("[code {code}]"),
                Item::Image { alt, .. } => {
                    format!("[picture {}]", alt.plain_text())
                }
                Item::List { bullets, .. } => bullets
                    .iter()
                    .map(|bullet| format!("[{}]", shown(bullet.items())))
                    .collect(),
                Item::Quote(items) => format!("[{}]", shown(items)),
                Item::Rule => String::from("[rule]"),
                Item::DisplayMath(latex) => format!("[math {latex}]"),
                Item::Table { columns, rows } => columns
                    .iter()
                    .map(|column| &column.header)
                    .chain(rows.iter().flat_map(Row::cells))
                    .map(|cell| format!("[{}]", shown(cell)))
                    .collect(),
            };
            out.push(' ');
        }
        out.trim_end().to_owned()
    }

    fn read(markdown: &str) -> String {
        shown(&parse(markdown).collect::<Vec<_>>())
    }

    #[test]
    fn every_word_is_shown() {
        for (markdown, expected) in [
            (
                "Before\n\n    the last answer",
                "Before [code the last answer]",
            ),
            (
                "It is 42 ![a graph](g.png) so",
                "It is 42  [picture a graph]  so",
            ),
            ("- a\n\n      b\n- c", "[a [code b\n]][c]"),
            ("<div>\nMy <b>answer</b>\n</div>\n\nNext", "My answer Next"),
            (
                "<div>Q<b>1</b><br>5<BR/>six<p>One</p><p>two &amp; 3</div>",
                "Q1\n5\nsix\nOne\ntwo & 3",
            ),
            (
                "<table><tr><td>Ann</td><td>90</td></tr><tr><td>Bo</td></tr></table>",
                "Ann 90\nBo",
            ),
            ("<!-- a note -->\n\n<style>p {}</style>", ""),
            ("| a |\n|---|\n| 1<br>2 |", "[a][1\n2]"),
        ] {
            assert_eq!(read(markdown), expected, "{markdown:?}");
        }
    }

    #[test]
    fn simple_math_is_written_out() {
        for (markdown, expected) in [
            (r"$3\frac{1}{2}x$", "3\u{2009}1⁄2\u{2009}x"),
            (r"$\text{mol}^{-1}$", "mol⁻¹"),
            (r"$\Delta G^{\circ\prime}$", "Δ G°′"),
            (r"$k_{cat} = 10^{q}$", "kcat = 10^(q)"),
            (r"$G^\circ + H_2O$", "G° + H₂O"),
            (r"$x^\ast y^\dagger 10^{-3}$", "x* y† 10⁻³"),
            ("$5 and $10", "$5 and $10"),
            ("`$x^{-1}$` and $y^{-1}$", "$x^{-1}$ and y⁻¹"),
            ("| a |\n|---|\n| $\\text{mol}^{-1}$ |", "[a][mol⁻¹]"),
        ] {
            assert_eq!(read(markdown), expected, "{markdown:?}");
        }
    }

    #[test]
    fn a_formula_is_set_in_letters_of_its_own() {
        let Some(Item::Paragraph(text)) =
            parse("a **b $x$ 2** *c* $K_m$").next()
        else {
            panic!("a paragraph");
        };
        let spans = text.spans(Style::from(&Theme::Light));
        let fonts: Vec<_> = spans
            .iter()
            .map(|span| (span.text.as_ref(), span.font.unwrap()))
            .collect();
        let body = Font::default();
        let math = Font {
            family: MATH_FAMILY,
            ..body
        };
        let bold = |font| Font {
            weight: font::Weight::Bold,
            ..font
        };
        let slanted = |font| Font {
            style: font::Style::Italic,
            ..font
        };
        assert_eq!(
            fonts,
            [
                ("a ", body),
                ("b ", bold(body)),
                ("x", slanted(bold(math))),
                (" 2", bold(body)),
                (" ", body),
                ("c", slanted(body)),
                (" ", body),
                ("K", slanted(math)),
                ("m", slanted(math)),
            ]
        );

        let heading = text.spans(Style {
            font: Font {
                weight: font::Weight::Semibold,
                ..body
            },
            ..Style::from(&Theme::Light)
        });
        let [.., word, _, _, letter] = &heading[..] else {
            panic!("the same words");
        };
        assert_eq!(word.font.unwrap().weight, font::Weight::Semibold);
        assert_eq!(letter.font, Some(slanted(bold(math))));
    }

    #[test]
    fn text_that_arrives_in_parts_reads_as_the_whole_does() {
        let markdown = "# A\n\n1. one ![p](q) two\n\n2. **three**\nfour\n\n\
            See [this] and [x](y).\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n\
            - b\n* c\n\n    code\n\n[this]: http://a.example/b\n";
        let whole = read(markdown);
        for size in 1..9 {
            let mut content = Content::default();
            for part in markdown.as_bytes().chunks(size) {
                content.push_str(str::from_utf8(part).unwrap());
            }
            assert_eq!(shown(content.items()), whole, "{size} at a time");
        }
    }

    #[test]
    fn only_a_block_at_the_very_start_is_information_about_the_document() {
        for mark in ["---", "+++"] {
            let below =
                format!("a\n\n{mark}\nb\n\n{mark}\nc\n\n{mark}\nd\n{mark}\ne");
            let above = format!("\n{mark}\nb\n{mark}\n");
            let first = format!("{mark}\ntitle: x\n{mark}\n{below}");
            for (text, words) in
                [(&below, "abcde"), (&above, "b"), (&first, "abcde")]
            {
                let mut content = Content::default();
                content.push_str(text);
                for read in [read(text), shown(content.items())] {
                    let letters: String = read
                        .replace("[rule]", "")
                        .chars()
                        .filter(char::is_ascii_alphabetic)
                        .collect();
                    assert_eq!(letters, words, "{text:?}: {read}");
                }
            }
        }
    }

    #[test]
    fn nesting_without_end_stays_shallow() {
        fn depth(items: &[Item]) -> usize {
            items
                .iter()
                .map(|item| match item {
                    Item::Quote(items) => 1 + depth(items),
                    _ => 0,
                })
                .max()
                .unwrap_or(0)
        }
        let quotes: Vec<_> = parse(&">".repeat(9000)).collect();
        assert!(depth(&quotes) <= DEEPEST);
        let deep = ">".repeat(9000) + " deep";
        assert!(read(&deep).contains("deep"));

        let roots =
            format!("${}x{}$", r"\sqrt{".repeat(9000), "}".repeat(9000));
        assert!(read(&roots).contains("sqrt"));
    }
}
