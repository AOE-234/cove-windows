//! The fonts Windows has, for PDFs that name one without carrying it.

use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, CStr, CString};
use std::mem::ManuallyDrop;
use std::path::Path;
use std::ptr;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

use mupdf_sys::*;

use crate::{Buffer, Font};

pub(crate) unsafe extern "C" fn load_system_font(
    _: *mut fz_context,
    name: *const c_char,
    bold: c_int,
    italic: c_int,
    needs_exact_metrics: c_int,
) -> *mut fz_font {
    // SAFETY: MuPDF passes a C string, or null.
    let name = unsafe { font_name(name) };
    found(|| by_name(name?, bold != 0, italic != 0, needs_exact_metrics != 0))
}

pub(crate) unsafe extern "C" fn load_system_cjk_font(
    _: *mut fz_context,
    name: *const c_char,
    ordering: c_int,
    serif: c_int,
) -> *mut fz_font {
    // SAFETY: MuPDF passes a C string, or null.
    let name = unsafe { font_name(name) };
    found(|| {
        name.and_then(|name| by_name(name, false, false, false))
            .or_else(|| east_asian(ordering, serif != 0))
    })
}

unsafe fn font_name<'a>(name: *const c_char) -> Option<&'a CStr> {
    // SAFETY: checked for null here, and otherwise the caller's to promise.
    (!name.is_null()).then(|| unsafe { CStr::from_ptr(name) })
}

/// Hands MuPDF the font, or null. A panic must not reach its C code, which
/// would end the program: it counts as no font.
fn found(find: impl FnOnce() -> Option<Font> + std::panic::UnwindSafe) -> *mut fz_font {
    match std::panic::catch_unwind(find) {
        Ok(Some(font)) => ManuallyDrop::new(font).inner,
        _ => ptr::null_mut(),
    }
}

/// The families that PDFs name most, without spaces, with their regular, bold,
/// italic and bold italic faces. `prev_windows::fonts` knows the first three.
const FAMILIES: [(&str, [&str; 4]); 7] = [
    (
        "Helvetica",
        [
            "Helvetica",
            "Helvetica-Bold",
            "Helvetica-Oblique",
            "Helvetica-BoldOblique",
        ],
    ),
    (
        "Times",
        [
            "Times-Roman",
            "Times-Bold",
            "Times-Italic",
            "Times-BoldItalic",
        ],
    ),
    (
        "Courier",
        [
            "Courier",
            "Courier-Bold",
            "Courier-Oblique",
            "Courier-BoldOblique",
        ],
    ),
    (
        "Arial",
        [
            "ArialMT",
            "Arial-BoldMT",
            "Arial-ItalicMT",
            "Arial-BoldItalicMT",
        ],
    ),
    (
        "TimesNewRoman",
        [
            "TimesNewRomanPSMT",
            "TimesNewRomanPS-BoldMT",
            "TimesNewRomanPS-ItalicMT",
            "TimesNewRomanPS-BoldItalicMT",
        ],
    ),
    (
        "CourierNew",
        [
            "CourierNewPSMT",
            "CourierNewPS-BoldMT",
            "CourierNewPS-ItalicMT",
            "CourierNewPS-BoldItalicMT",
        ],
    ),
    (
        "Georgia",
        [
            "Georgia",
            "Georgia-Bold",
            "Georgia-Italic",
            "Georgia-BoldItalic",
        ],
    ),
];

/// The name without the six letters and `+` in front of the name of a subset.
fn without_tag(name: &str) -> &str {
    let tagged = |tag: &str| tag.len() == 6 && tag.bytes().all(|b| b.is_ascii_uppercase());
    match name.split_once('+') {
        Some((tag, rest)) if tagged(tag) => rest,
        _ => name,
    }
}

/// Windows programs write `Arial,Bold` for the face that is called
/// `Arial-BoldMT`. Only plain styles count: Arial Black is another family.
fn styled(name: &str, bold: bool, italic: bool) -> Option<&'static str> {
    let name = name.replace(' ', "");
    let (family, style) = name.split_once([',', '-']).unwrap_or((&name, ""));
    let (heavy, slanted) = match style.strip_suffix("MT").unwrap_or(style) {
        "" | "Regular" => (false, false),
        "Bold" => (true, false),
        "Italic" | "Oblique" => (false, true),
        "BoldItalic" | "BoldOblique" => (true, true),
        _ => return None,
    };
    let family = ["PSMT", "MT", "PS"]
        .iter()
        .find_map(|end| family.strip_suffix(end))
        .unwrap_or(family);
    let index = usize::from(bold || heavy) + 2 * usize::from(italic || slanted);
    FAMILIES
        .iter()
        .find(|known| known.0 == family)
        .map(|known| known.1[index])
}

fn by_name(name: &CStr, bold: bool, italic: bool, needs_exact_metrics: bool) -> Option<Font> {
    let name = name
        .to_str()
        .ok()
        .map(without_tag)
        .filter(|name| !name.is_empty())?;
    let font = ask_windows(name, bold, italic)
        .or_else(|| ask_windows(styled(name, bold, italic)?, bold, italic))?;
    let exact = (!bold || font.is_bold()) && (!italic || font.is_italic());
    (exact || !needs_exact_metrics).then_some(font)
}

type Wanted = (String, bool, bool);

/// Looking for a font that is not there takes time, and a PDF often names one on
/// every page. It is asked again a minute later, as the font may be added.
fn ask_windows(name: &str, bold: bool, italic: bool) -> Option<Font> {
    static MISSING: Mutex<BTreeMap<Wanted, Instant>> = Mutex::new(BTreeMap::new());
    let wanted = (name.to_owned(), bold, italic);
    let asked = MISSING.lock().ok()?.get(&wanted).copied();
    if asked.is_some_and(|asked| asked.elapsed() < Duration::from_secs(60)) {
        return None;
    }
    let font = read_before(&wanted).or_else(|| read(&wanted));
    if font.is_none() {
        let mut missing = MISSING.lock().ok()?;
        if missing.len() < 1000 || missing.contains_key(&wanted) {
            missing.insert(wanted, Instant::now());
        }
    }
    font
}

/// The bytes of a font file. Each font made from them holds the buffer too, and so
/// does each PDF such a font was put into, so they stay as long as anybody reads them.
struct File(Buffer);

// SAFETY: the buffer is fixed, so nobody moves or changes its bytes. MuPDF counts
// its holders in one step, and a buffer belongs to no thread.
unsafe impl Send for File {}
unsafe impl Sync for File {}

impl File {
    fn is_used(self: &Arc<Self>) -> bool {
        // SAFETY: the buffer is ours, and this only reads its count.
        Arc::strong_count(self) > 1 || unsafe { mupdf_buffer_is_held(self.0.inner) }
    }
}

/// MuPDF asks again for every font a PDF names, and wants a font of its own each
/// time. Some files have tens of megabytes, so all fonts of one file share its bytes.
struct Held {
    /// The one asked for last is at the end.
    files: Vec<Arc<File>>,
    /// The place in the file.
    names: BTreeMap<Wanted, (i32, Weak<File>)>,
}

/// So much stays for the next PDF when no font needs it any more.
const UNUSED: usize = 64 << 20;

static HELD: Mutex<Held> = Mutex::new(Held {
    files: Vec::new(),
    names: BTreeMap::new(),
});

fn held() -> MutexGuard<'static, Held> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

impl Held {
    fn asked_for_last(&mut self, at: usize) -> Arc<File> {
        let file = self.files.remove(at);
        self.files.push(file.clone());
        file
    }

    /// The name of a subset, a style and the family can all lead to one file.
    fn file_with(&mut self, data: &[u8]) -> Option<Arc<File>> {
        if let Some(at) = self.files.iter().position(|file| file.0.as_bytes() == data) {
            return Some(self.asked_for_last(at));
        }
        let buffer = Buffer::from_bytes(data).ok()?;
        // SAFETY: nobody else has the buffer yet.
        unsafe { mupdf_fix_buffer(buffer.inner) };
        let file = Arc::new(File(buffer));
        self.files.push(file.clone());
        self.give_back();
        Some(file)
    }

    fn give_back(&mut self) {
        let mut room = UNUSED;
        let mut newest_first = std::mem::take(&mut self.files);
        newest_first.reverse();
        newest_first.retain(|file| {
            if file.is_used() {
                return true;
            }
            let left = room.checked_sub(file.0.as_bytes().len());
            room = left.unwrap_or(room);
            left.is_some()
        });
        newest_first.reverse();
        self.files = newest_first;
        self.names.retain(|_, (_, file)| file.strong_count() > 0);
    }
}

/// Called when a PDF is closed, as nobody may ask for a font for a long time.
pub(crate) fn give_back() {
    held().give_back();
}

fn read_before(wanted: &Wanted) -> Option<Font> {
    let mut held = held();
    let (index, file) = held.names.get(wanted)?;
    let (index, file) = (*index, file.upgrade()?);
    let at = held
        .files
        .iter()
        .position(|known| Arc::ptr_eq(known, &file))?;
    held.asked_for_last(at);
    drop(held);
    Font::from_buffer(&CString::new(wanted.0.as_str()).ok()?, index, &file.0).ok()
}

fn read(wanted: &Wanted) -> Option<Font> {
    let (name, bold, italic) = wanted;
    let (path, index) = prev_windows::fonts::find(name, *bold, *italic)?;
    let index = index as i32;
    let file = held().file_with(&std::fs::read(path).ok()?)?;
    let font = Font::from_buffer(&CString::new(name.as_str()).ok()?, index, &file.0).ok()?;
    held()
        .names
        .insert(wanted.clone(), (index, Arc::downgrade(&file)));
    Some(font)
}

/// Fonts every edition of Windows 10 and 11 installs, whatever its
/// language. The older MingLiU, Batang and KaiTi are optional downloads.
/// Yu Gothic's Regular is so thin that small text turns grey, so Medium it is.
fn east_asian(ordering: c_int, serif: bool) -> Option<Font> {
    // Every PDF that names such a font shares one copy.
    static FILES: [OnceLock<Option<Vec<u8>>>; 6] = [const { OnceLock::new() }; 6];
    const NAMES: [(&str, &CStr); 6] = [
        ("msyh.ttc", c"MicrosoftYaHei"),
        ("simsun.ttc", c"SimSun"),
        ("msjh.ttc", c"MicrosoftJhengHei"),
        ("YuGothM.ttc", c"YuGothic-Medium"),
        ("msgothic.ttc", c"MS-Gothic"),
        ("malgun.ttf", c"MalgunGothic"),
    ];
    const SIMPLIFIED: c_int = FZ_ADOBE_GB as c_int;
    const TRADITIONAL: c_int = FZ_ADOBE_CNS as c_int;
    const JAPANESE: c_int = FZ_ADOBE_JAPAN as c_int;
    const KOREAN: c_int = FZ_ADOBE_KOREA as c_int;
    let choices: &[usize] = match (ordering, serif) {
        (SIMPLIFIED, true) => &[1, 0],
        (SIMPLIFIED, false) => &[0, 1],
        (TRADITIONAL, _) => &[2, 0, 1],
        (JAPANESE, _) => &[3, 4, 0],
        (KOREAN, _) => &[5, 0],
        _ => &[],
    };
    choices.iter().find_map(|&file| {
        let (file_name, name) = NAMES[file];
        let data = FILES[file].get_or_init(|| {
            let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
            std::fs::read(Path::new(&root).join("Fonts").join(file_name)).ok()
        });
        Font::from_static(name, data.as_deref()?).ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_a_style_or_a_tag_means_the_face() {
        let plain = |name| styled(without_tag(name), false, false);
        assert_eq!(plain("Arial,Bold"), Some("Arial-BoldMT"));
        assert_eq!(plain("BMDGHB+TimesNewRoman"), Some("TimesNewRomanPSMT"));
        assert_eq!(
            plain("Times New Roman,BoldItalic"),
            Some("TimesNewRomanPS-BoldItalicMT")
        );
        assert_eq!(plain("CourierNewPS-BoldMT"), Some("CourierNewPS-BoldMT"));
        assert_eq!(plain("Helvetica,Italic"), Some("Helvetica-Oblique"));
        assert_eq!(styled("Georgia", true, true), Some("Georgia-BoldItalic"));
        for other in [
            "Arial-Black",
            "Helvetica-Light",
            "ArialNarrow,Bold",
            "ArialUnicodeMS",
            "abcdef+Arial",
            "Calibri",
        ] {
            assert_eq!(plain(other), None, "{other}");
        }
        for face in FAMILIES.iter().flat_map(|family| family.1) {
            assert!(ask_windows(face, false, false).is_some(), "{face}");
        }
        assert!(by_name(c"ABCDEF+Arial,Bold", false, false, true).is_some_and(|f| f.is_bold()));
    }

    #[test]
    fn fonts_of_one_file_share_its_bytes() {
        let wanted = |name: &str| (name.to_owned(), false, false);
        let first = by_name(c"Verdana", false, false, false).unwrap();
        let second = by_name(c"Verdana", false, false, false).unwrap();
        let held = held();
        let (_, file) = &held.names[&wanted("Verdana")];
        let file = file.upgrade().unwrap();
        assert!(file.is_used());
        let same = |known: &&Arc<File>| known.0.as_bytes() == file.0.as_bytes();
        assert_eq!(held.files.iter().filter(same).count(), 1);
        drop((first, second));
    }

    #[test]
    fn a_font_without_a_name_is_none_unless_its_writing_is_known() {
        let font =
            |ordering| unsafe { load_system_cjk_font(ptr::null_mut(), ptr::null(), ordering, 0) };
        assert!(unsafe { load_system_font(ptr::null_mut(), ptr::null(), 0, 0, 0) }.is_null());
        assert!(font(-1).is_null());
        let japanese = font(FZ_ADOBE_JAPAN as c_int);
        assert!(!japanese.is_null());
        unsafe { fz_drop_font(crate::context(), japanese) };
    }
}
