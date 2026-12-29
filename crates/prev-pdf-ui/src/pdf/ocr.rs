//! The words of a scanned page, read from its picture on the computer itself
//! by Windows' own text recognition. The page is drawn as it shows, cropped
//! and turned, and each word's corners are mapped back to page points in a
//! standard `TextLayout`, so selecting, copying, highlighting and Find work
//! as they do on a PDF's own text.

use prev_pdf::engine::{Bitmap, PageDisplay, page_pixels};
use prev_pdf::geometry::{PixelRect, Point, Quad, Size};
use prev_pdf::text::{TextChar, TextLayout, TextLine};
use prev_windows::ocr::Word;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, PoisonError, RwLock, RwLockReadGuard, TryLockError};
use std::time::{Duration, Instant};

use crate::i18n::Describe;

/// Whether scans are read without being asked, until the setting says. Not in
/// tests of the whole app, where one still running at the end is cut off.
pub const BY_ITSELF: bool = cfg!(any(test, not(feature = "test-support")));

/// The pictures being read, several at once if need be, until Cove ends.
struct Readings {
    running: RwLock<()>,
    ending: AtomicBool,
}

static READINGS: Readings = Readings {
    running: RwLock::new(()),
    ending: AtomicBool::new(false),
};

impl Readings {
    fn begin(&self) -> Result<RwLockReadGuard<'_, ()>, String> {
        let here = self.running.read().unwrap_or_else(PoisonError::into_inner);
        if self.ending.load(Ordering::SeqCst) {
            return Err("Cove is ending.".to_owned());
        }
        Ok(here)
    }

    /// Begins no more readings, and waits for those running.
    fn finish(&self, longest: Duration) {
        self.ending.store(true, Ordering::SeqCst);
        let started = Instant::now();
        while matches!(self.running.try_write(), Err(TryLockError::WouldBlock))
            && started.elapsed() < longest
        {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Stops the reading of pictures for good, once all is saved. As a program
/// ends, Windows stops its threads wherever they are and then unloads what
/// they work with, its own reader included. A reading that takes too long is
/// not waited for, so that Quit never hangs.
pub fn finish_before_exit() {
    READINGS.finish(Duration::from_secs(2));
}

/// The words in a picture, with coordinates as fractions of its size. Takes
/// a moment, so not on the window's thread.
pub fn recognize_image(bitmap: Bitmap) -> Result<TextLayout, String> {
    recognize(bitmap, Size::new(1., 1.), 1., 1.)
}

/// A letter the file draws without saying which letter it is. It reads as
/// this replacement mark, so Find can never match it.
const UNREADABLE: char = '\u{FFFD}';

/// The words `recognised` from the picture of the page that sit where the
/// page's own letters are unreadable, as lines of their own. Words the
/// file spells out are left to the file, so nothing is found twice.
pub fn unreadable_patch(native: &TextLayout, recognised: &TextLayout) -> TextLayout {
    use prev_pdf::geometry::Rect;
    let spots: Vec<Rect> = native
        .lines
        .iter()
        .flat_map(|line| line.chars.iter())
        .filter(|ch| ch.character == UNREADABLE)
        .map(|ch| {
            let at = ch.quad.bounds();
            let (dx, dy) = (at.height() * 0.15, at.height() * 0.25);
            Rect::new(at.x0 - dx, at.y0 - dy, at.x1 + dx, at.y1 + dy)
        })
        .collect();
    if spots.is_empty() {
        return TextLayout::default();
    }
    let unreadable_under = |bounds: Rect| {
        let (x, y) = ((bounds.x0 + bounds.x1) / 2.0, (bounds.y0 + bounds.y1) / 2.0);
        spots
            .iter()
            .any(|spot| x >= spot.x0 && x <= spot.x1 && y >= spot.y0 && y <= spot.y1)
    };
    let mut lines = Vec::new();
    let mut finish = |run: &mut Vec<TextChar>| {
        while run.last().is_some_and(|ch| ch.character.is_whitespace()) {
            run.pop();
        }
        if let Some(bounds) = run
            .iter()
            .map(|ch| ch.quad.bounds())
            .reduce(|a, b| a.union(&b))
        {
            lines.push(TextLine {
                bounds,
                chars: std::mem::take(run),
            });
        }
        run.clear();
    };
    for line in &recognised.lines {
        let mut run: Vec<TextChar> = Vec::new();
        for ch in &line.chars {
            if ch.character.is_whitespace() {
                if !run.is_empty() {
                    run.push(*ch);
                }
            } else if unreadable_under(ch.quad.bounds()) {
                run.push(*ch);
            } else {
                finish(&mut run);
            }
        }
        finish(&mut run);
    }
    TextLayout { lines }
}

const TARGET_SCALE: f32 = 2.75; // ~198 DPI — crisp even for small footnotes
const MAX_SIDE_PX: f32 = 3200.0;
const MAX_AREA_PX: f64 = 8_000_000.0;

fn is_effectively_blank(rgba: &[u8]) -> bool {
    let (pixels, _) = rgba.as_chunks::<4>();
    let Some(first) = pixels.first() else {
        return true;
    };
    let inked = |pixel: &[u8; 4]| pixel.iter().zip(first).any(|(a, b)| a.abs_diff(*b) > 14);
    // Every 31st pixel finds most ink at once, but misses a narrow column.
    !pixels.iter().step_by(31).any(inked) && !pixels.iter().any(inked)
}

/// The words on the page `display` draws, in page points; none on a blank
/// page. Takes a moment, so not on the window's thread.
pub fn recognize_page(display: &dyn PageDisplay) -> Result<TextLayout, String> {
    draw(display).and_then(read)
}

/// The same for a page read without being asked: `None` if `wanted` was given
/// up by the time it is this page's turn.
pub fn recognize_wanted_page(
    display: &dyn PageDisplay,
    wanted: &prev_pdf::worker::Ticket,
) -> Option<Result<TextLayout, String>> {
    let drawn = (!wanted.is_cancelled()).then(|| draw(display))?;
    let _turn = Turn::take();
    (!wanted.is_cancelled()).then(|| drawn.and_then(read))
}

/// One of the few places for pages read without being asked. Windows reads a
/// picture on one core, so a computer with many reads some side by side, and
/// one with few keeps the rest for drawing.
struct Turn;

static TAKEN: Mutex<usize> = Mutex::new(0);
static LEFT: Condvar = Condvar::new();

impl Turn {
    fn take() -> Self {
        let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
        let places = (cores / 4).clamp(1, 3);
        let taken = TAKEN.lock().unwrap_or_else(PoisonError::into_inner);
        *LEFT
            .wait_while(taken, |taken| *taken >= places)
            .unwrap_or_else(PoisonError::into_inner) += 1;
        Self
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *TAKEN.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        LEFT.notify_one();
    }
}

/// The most pages Find reads at once.
pub const MOST_AT_ONCE: usize = 4;

/// Works out `read` for each number below `count`, several side by side as
/// each keeps one core busy, and hands what it gives to `send` in order.
/// Ends early once `read` has nothing to give or `send` says no.
pub fn side_by_side<T: Send>(
    count: usize,
    read: impl Fn(usize) -> Option<T> + Sync,
    send: impl FnMut(T) -> bool + Send,
) {
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    let next = AtomicUsize::new(0);
    let done = Mutex::new((0, BTreeMap::new(), send));
    let work = || {
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(result) = (at < count).then(|| read(at)).flatten() else {
                return;
            };
            let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
            let (sent, waiting, send) = &mut *done;
            waiting.insert(at, result);
            while let Some(result) = waiting.remove(sent) {
                *sent += 1;
                if !send(result) {
                    // Nor is a page still being read handed over.
                    *sent = usize::MAX;
                    next.store(count, Ordering::Relaxed);
                    return;
                }
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..(cores / 2).clamp(1, MOST_AT_ONCE).min(count) {
            scope.spawn(work);
        }
        work();
    });
}

/// A page's picture, the page's size, and the picture's size in points.
type Drawn = (Bitmap, Size, f32, f32);

/// Draws the page for [`read`]; `None` for one without a size.
fn draw(display: &dyn PageDisplay) -> Result<Option<Drawn>, String> {
    let size = display.size();
    if !(size.width.is_finite() && size.height.is_finite() && size.width > 1.0 && size.height > 1.0)
    {
        return Ok(None);
    }
    let mut scale = TARGET_SCALE;
    let max_side = size.width.max(size.height);
    if max_side * scale > MAX_SIDE_PX {
        scale = (MAX_SIDE_PX / max_side).min(scale);
    }
    let area = f64::from(size.width) * f64::from(size.height);
    if area * f64::from(scale) * f64::from(scale) > MAX_AREA_PX {
        scale = ((MAX_AREA_PX / area).sqrt() as f32).min(scale);
    }
    let mut scale = scale.max(1.0 / max_side.max(1.0));
    let (mut pw, mut ph) = page_pixels(size, scale);
    while u64::from(pw) * u64::from(ph) > MAX_AREA_PX as u64 && scale > 0.01 {
        scale *= 0.995;
        (pw, ph) = page_pixels(size, scale);
    }
    let bitmap = display
        .render(
            scale,
            PixelRect {
                x: 0,
                y: 0,
                width: pw,
                height: ph,
            },
        )
        .map_err(|err| err.describe())?;
    let width = bitmap.width as f32 / scale;
    let height = bitmap.height as f32 / scale;
    Ok(Some((bitmap, size, width, height)))
}

fn read(drawn: Option<Drawn>) -> Result<TextLayout, String> {
    drawn.map_or_else(
        || Ok(TextLayout::default()),
        |(bitmap, size, width, height)| recognize(bitmap, size, width, height),
    )
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn subdivide_quad(quad: Quad, text: &str, out: &mut Vec<TextChar>) {
    let count = text.chars().count();
    if count == 0 {
        return;
    }
    let inv = 1.0 / count as f32;
    for (i, ch) in text.chars().enumerate() {
        let t0 = i as f32 * inv;
        let t1 = (i + 1) as f32 * inv;
        out.push(TextChar {
            character: ch,
            quad: Quad {
                ul: lerp(quad.ul, quad.ur, t0),
                ur: lerp(quad.ul, quad.ur, t1),
                ll: lerp(quad.ll, quad.lr, t0),
                lr: lerp(quad.ll, quad.lr, t1),
            },
        });
    }
}

/// `bitmap` covers `width` by `height` points of a page of `size`.
fn recognize(bitmap: Bitmap, size: Size, width: f32, height: f32) -> Result<TextLayout, String> {
    if bitmap.width == 0 || bitmap.height == 0 || is_effectively_blank(&bitmap.pixels) {
        return Ok(TextLayout::default());
    }
    if bitmap.pixels.len() < bitmap.width as usize * bitmap.height as usize * 4 {
        return Err("Rendered bitmap shorter than expected".to_owned());
    }
    let _reading = READINGS.begin()?;
    let read = prev_windows::ocr::read(bitmap.width, bitmap.height, &bitmap.pixels, || {
        READINGS.ending.load(Ordering::SeqCst)
    })?;
    let point = |(x, y): (f32, f32)| {
        Point::new(
            (x * width).clamp(0., size.width),
            (y * height).clamp(0., size.height),
        )
    };
    let lines = read.iter().filter_map(|words| line(words, point)).collect();
    let mut layout = TextLayout { lines };
    layout.normalize_reading_order();
    Ok(layout)
}

/// Chinese and Japanese set no space between words.
fn is_spaceless(letter: Option<char>) -> bool {
    letter.is_some_and(|c| matches!(c, '\u{3000}'..='\u{9fff}' | '\u{f900}'..='\u{ffef}'))
}

fn line(words: &[Word], point: impl Fn((f32, f32)) -> Point) -> Option<TextLine> {
    let quad = |word: &Word| {
        let [ul, ur, ll, lr] = word.corners.map(&point);
        Quad { ul, ur, ll, lr }
    };
    let mut chars = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let here = quad(word);
        if let Some(before) = at.checked_sub(1).map(|at| &words[at])
            && !(is_spaceless(before.text.chars().last()) && is_spaceless(word.text.chars().next()))
        {
            let last = quad(before);
            let gap = Quad {
                ul: last.ur,
                ur: here.ul,
                ll: last.lr,
                lr: here.ll,
            };
            subdivide_quad(gap, " ", &mut chars);
        }
        subdivide_quad(here, &word.text, &mut chars);
    }
    let bounds = chars
        .iter()
        .map(|ch| ch.quad.bounds())
        .reduce(|a, b| a.union(&b))?;
    Some(TextLine { bounds, chars })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use prev_pdf::engine::Engine;

    #[test]
    fn pages_read_side_by_side_are_handed_over_in_order() {
        let mut given = Vec::new();
        let slow_first = |at: usize| {
            std::thread::sleep(Duration::from_millis(if at.is_multiple_of(3) {
                20
            } else {
                1
            }));
            Some(at)
        };
        side_by_side(9, slow_first, |at| {
            given.push(at);
            at < 6
        });
        assert_eq!(given, [0, 1, 2, 3, 4, 5, 6]);
    }

    pub(in crate::pdf) fn make_scanned_pdf(text: &str, rotate_deg: i32) -> Vec<u8> {
        // Render bold crisp text onto an opaque white raster image via resvg,
        // then embed ONLY the raster image inside a PDF page (zero embedded text!).
        let svg_xml = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="600" height="240" viewBox="0 0 600 240">
                <rect width="600" height="240" fill="#FFFFFF"/>
                <text x="40" y="130" font-family="Arial" font-size="44" font-weight="bold" fill="#111111">{text}</text>
            </svg>"##
        );
        let svg = prev_image::svg::Svg::parse_generated(svg_xml.as_bytes()).expect("parse svg");
        let frame = svg.render(2.0).expect("render svg");
        let bitmap = prev_pdf::engine::Bitmap {
            width: frame.width,
            height: frame.height,
            pixels: frame.pixels,
        };
        let pdf_bytes =
            prev_pdf::image_page_document(&bitmap, prev_pdf::geometry::Size::new(600.0, 240.0))
                .expect("wrap image as pdf");
        if rotate_deg == 0 {
            return pdf_bytes;
        }
        let mut doc = prev_pdf::mupdf_engine::MupdfEngine
            .open_bytes(&pdf_bytes)
            .unwrap();
        let steps = (rotate_deg.rem_euclid(360)) / 90;
        if steps > 0 {
            doc.rotate_page(0, steps).unwrap();
        }
        doc.copy_whole().unwrap()
    }

    #[test]
    fn words_are_read_and_placed_on_a_scan_turned_any_way() {
        let engine = prev_pdf::mupdf_engine::MupdfEngine;
        for rot in [0, 90, 180, 270] {
            let pdf_bytes = make_scanned_pdf("Photosynthesis Exam", rot);
            let doc = engine.open_bytes(&pdf_bytes).expect("open scanned pdf");
            let display = doc.display(0).expect("page display");
            // Native PDF text must be completely empty (pure raster scan).
            assert!(display.text().unwrap().is_empty(), "rot={rot}");

            let ocr = recognize_page(&*display).expect("read the page");
            assert!(!ocr.is_empty(), "expected words at rot={rot}");
            let all_text = ocr
                .select_all()
                .map(|sel| ocr.text(sel))
                .unwrap_or_default();
            assert!(
                all_text.to_lowercase().contains("photosynthesis"),
                "rot={rot}, recognized={all_text:?}"
            );
            let matches = ocr.search("exam");
            assert!(
                !matches.is_empty(),
                "expected search match at rot={rot}, recognized={all_text:?}"
            );
            let size = display.size();
            let rect = matches[0].bounds();
            assert!(
                rect.x0 >= 0.0
                    && rect.y0 >= 0.0
                    && rect.x1 <= size.width + 1.0
                    && rect.y1 <= size.height + 1.0,
                "match quad out of page bounds at rot={rot}: {rect:?} vs {size:?}"
            );
        }
    }

    #[test]
    fn ocr_highlight_saves_aligned_quadpoints_without_mutating_scan_on_read() {
        use prev_pdf::annotation::{Annotation, Kind, Rgb, TextMarkup};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scanned-notes.pdf");
        let original = make_scanned_pdf("Mitochondria Energy", 0);
        std::fs::write(&path, &original).unwrap();

        let engine = prev_pdf::mupdf_engine::MupdfEngine;
        let mut doc = engine.open(&path).expect("open");
        let display = doc.display(0).expect("display");
        assert!(display.text().unwrap().is_empty());

        let ocr = recognize_page(&*display).expect("read the page");
        // Reading the picture must not touch the file on disk.
        assert_eq!(std::fs::read(&path).unwrap(), original);

        let hits = ocr.search("Energy");
        assert!(!hits.is_empty(), "expected Energy match");
        let highlight_rect = hits[0].bounds();
        let quads = hits[0].quads.clone();
        let mut annot = Annotation::new(
            "ocr-hl-1",
            Kind::Markup {
                style: TextMarkup::Highlight,
                quads: quads.clone(),
            },
            highlight_rect,
        );
        annot.style.color = Some(Rgb::new(1.0, 0.9, 0.3));
        annot.style.opacity = 0.5;
        doc.add_annotation(0, &annot, None).expect("add highlight");
        let saved = doc.copy_whole().expect("save");
        let reopened = engine.open_bytes(&saved).expect("reopen saved pdf");
        let saved_annots = reopened.annotations(0).expect("read annotations");
        assert_eq!(saved_annots.len(), 1);
        match &saved_annots[0].kind {
            Kind::Markup {
                style: TextMarkup::Highlight,
                quads: saved_quads,
            } => {
                assert!(!saved_quads.is_empty());
                let saved_bounds = saved_quads[0].bounds();
                assert!((saved_bounds.x0 - highlight_rect.x0).abs() < 2.0);
                assert!((saved_bounds.y0 - highlight_rect.y0).abs() < 2.0);
            }
            other => panic!("expected saved highlight markup, got {other:?}"),
        }
    }
}

#[cfg(test)]
mod ending_tests {
    use super::*;

    fn readings() -> Readings {
        Readings {
            running: RwLock::new(()),
            ending: AtomicBool::new(false),
        }
    }

    /// Reads for `held` while the program ends, and gives how long the end
    /// waited, at most `longest`.
    fn waited(held: Duration, longest: Duration) -> Duration {
        let readings = readings();
        let (told, started) = std::sync::mpsc::channel();
        std::thread::scope(|threads| {
            let readings = &readings;
            threads.spawn(move || {
                let reading = readings.begin().unwrap();
                told.send(()).unwrap();
                std::thread::sleep(held);
                drop(reading);
            });
            started.recv().unwrap();
            let start = Instant::now();
            readings.finish(longest);
            let waited = start.elapsed();
            assert!(readings.begin().is_err(), "a reading began while ending");
            waited
        })
    }

    #[test]
    fn ending_waits_for_the_reading_under_way_but_not_for_ever() {
        let ms = Duration::from_millis;
        let short = waited(ms(300), ms(2000));
        assert!(short >= ms(200) && short < ms(1500), "{short:?}");
        let long = waited(ms(1500), ms(400));
        assert!(long >= ms(400) && long < ms(1200), "{long:?}");
    }

    #[test]
    fn ending_with_nothing_read_does_not_wait() {
        let readings = readings();
        readings.finish(Duration::ZERO);
        assert!(readings.begin().is_err());
    }
}

#[cfg(test)]
mod unreadable_tests {
    //! Pages whose printed letters the file does not name.
    use super::*;
    use prev_pdf::geometry::Rect;

    fn line(text: &str, x0: f32, y0: f32) -> TextLine {
        let chars: Vec<TextChar> = text
            .chars()
            .enumerate()
            .map(|(i, character)| TextChar {
                character,
                quad: Rect::new(
                    x0 + i as f32 * 6.0,
                    y0,
                    x0 + (i + 1) as f32 * 6.0,
                    y0 + 12.0,
                )
                .into(),
            })
            .collect();
        TextLine {
            bounds: Rect::new(x0, y0, x0 + text.chars().count() as f32 * 6.0, y0 + 12.0),
            chars,
        }
    }

    #[test]
    fn a_few_unreadable_letters_mark_a_page_for_reading() {
        let three = TextLayout {
            lines: vec![line("Name \u{FFFD}\u{FFFD}\u{FFFD}", 0.0, 0.0)],
        };
        assert!(
            !three.has_unreadable(),
            "a stray mark or three is not words"
        );
        let more = TextLayout {
            lines: vec![line(
                "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
                0.0,
                0.0,
            )],
        };
        assert!(more.has_unreadable());
        // Four unnamed symbols in a page of readable words: not worth it.
        let symbols = TextLayout {
            lines: vec![
                line(&"glycogen ".repeat(12), 0.0, 0.0),
                line("\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}", 0.0, 20.0),
            ],
        };
        assert!(!symbols.has_unreadable());
    }

    #[test]
    fn only_words_over_unreadable_letters_are_kept() {
        // The file: a readable handwritten note ("also protein", read by
        // the app that made it) beside printed words it cannot spell out.
        let native = TextLayout {
            lines: vec![
                line(
                    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD} \u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
                    0.0,
                    100.0,
                ),
                line("also protein", 300.0, 100.0),
            ],
        };
        // What reading the picture of the page found: the same row, both
        // the printed words and the handwriting.
        let recognised = TextLayout {
            lines: vec![line(
                "this protein                                      also protein",
                0.0,
                101.0,
            )],
        };
        let patch = unreadable_patch(&native, &recognised);
        let read: Vec<String> = patch
            .lines
            .iter()
            .map(|line| line.chars.iter().map(|ch| ch.character).collect())
            .collect();
        assert_eq!(read, ["this protein"]);
        let hits = patch.search("protein");
        assert_eq!(hits.len(), 1, "the handwritten one is the file's own");
        assert!(hits[0].bounds().x1 < 100.0);
    }

    #[test]
    fn a_page_the_file_spells_out_needs_no_patch() {
        let native = TextLayout {
            lines: vec![line("glycogen synthase", 0.0, 0.0)],
        };
        let recognised = native.clone();
        assert!(unreadable_patch(&native, &recognised).is_empty());
    }
}

#[cfg(test)]
mod blank_tests;
