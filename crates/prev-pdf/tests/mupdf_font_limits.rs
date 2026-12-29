#![allow(
    clippy::undocumented_unsafe_blocks,
    unsafe_code,
    reason = "The C functions of the font library"
)]

use mupdf_sys as _;
use std::ffi::{c_char, c_int, c_long, c_uint, c_void};
use std::ptr::null_mut;

#[repr(C)]
struct Memory {
    handed_out: *mut u64,
    alloc: extern "C" fn(*mut Memory, c_long) -> *mut c_void,
    free: extern "C" fn(*mut Memory, *mut c_void),
    realloc: extern "C" fn(*mut Memory, c_long, c_long, *mut c_void) -> *mut c_void,
}

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(block: *mut c_void, size: usize) -> *mut c_void;
    fn free(block: *mut c_void);
    fn FT_New_Library(memory: *mut Memory, library: *mut *mut c_void) -> c_int;
    fn FT_Add_Default_Modules(library: *mut c_void);
    fn FT_Done_Library(library: *mut c_void) -> c_int;
    fn FT_New_Memory_Face(
        library: *mut c_void,
        bytes: *const u8,
        size: c_long,
        index: c_long,
        face: *mut *mut c_void,
    ) -> c_int;
    fn FT_Done_Face(face: *mut c_void) -> c_int;
    fn FT_Set_Pixel_Sizes(face: *mut c_void, width: c_uint, height: c_uint) -> c_int;
    fn FT_Load_Glyph(face: *mut c_void, letter: c_uint, flags: c_int) -> c_int;
    fn FT_Get_Advance(face: *mut c_void, letter: c_uint, flags: c_int, width: *mut c_long)
    -> c_int;
    fn FT_Get_Name_Index(face: *mut c_void, name: *const c_char) -> c_uint;
}

const NO_SCALE: c_int = 1;

extern "C" fn hand_out(memory: *mut Memory, size: c_long) -> *mut c_void {
    unsafe {
        *(*memory).handed_out += size as u64;
        malloc(size as usize)
    }
}

extern "C" fn take_back(_: *mut Memory, block: *mut c_void) {
    unsafe { free(block) }
}

extern "C" fn resize(
    memory: *mut Memory,
    old: c_long,
    size: c_long,
    block: *mut c_void,
) -> *mut c_void {
    unsafe {
        *(*memory).handed_out += (size - old).max(0) as u64;
        realloc(block, size as usize)
    }
}

struct Font(*mut c_void);

impl Font {
    fn maps(&self) -> c_int {
        unsafe { *self.0.byte_add(56).cast() }
    }
    fn loads(&self, letter: c_uint, flags: c_int) -> bool {
        unsafe { FT_Load_Glyph(self.0, letter, flags) == 0 }
    }
    fn width(&self, name: &std::ffi::CStr) -> c_long {
        let mut width = 0;
        unsafe {
            let letter = FT_Get_Name_Index(self.0, name.as_ptr());
            assert_ne!(letter, 0);
            assert_eq!(FT_Get_Advance(self.0, letter, NO_SCALE, &raw mut width), 0);
            width
        }
    }
}

fn open<T>(bytes: &[u8], look: impl FnOnce(&Font) -> T) -> (Option<T>, u64) {
    let mut handed_out = 0;
    let mut memory = Memory {
        handed_out: &raw mut handed_out,
        alloc: hand_out,
        free: take_back,
        realloc: resize,
    };
    let (mut library, mut face) = (null_mut(), null_mut());
    let seen = unsafe {
        assert_eq!(FT_New_Library(&raw mut memory, &raw mut library), 0);
        FT_Add_Default_Modules(library);
        *memory.handed_out = 0;
        let size = bytes.len() as c_long;
        let failed = FT_New_Memory_Face(library, bytes.as_ptr(), size, 0, &raw mut face);
        let seen = (failed == 0).then(|| {
            FT_Set_Pixel_Sizes(face, 12, 12);
            let seen = look(&Font(face));
            FT_Done_Face(face);
            seen
        });
        FT_Done_Library(library);
        seen
    };
    (seen, handed_out)
}

fn words(numbers: &[i32]) -> Vec<u8> {
    let word = |number: &i32| (*number as u16).to_be_bytes();
    numbers.iter().flat_map(word).collect()
}

fn long(number: usize) -> [u8; 4] {
    (number as u32).to_be_bytes()
}

fn font_file(kind: &[u8; 4], letters: usize, own: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut head = vec![0; 54];
    head[1] = 1;
    head[12..16].copy_from_slice(&[0x5f, 0x0f, 0x3c, 0xf5]);
    head[18..20].copy_from_slice(&1000_u16.to_be_bytes());
    head[51] = 1;
    let mut most = [&[0, 1, 0, 0][..], &words(&[letters as i32])].concat();
    most.extend(words(&[100, 100, 100, 100, 2, 0, 0, 1, 0, 16, 1000, 4, 1]));
    let mut lines = vec![0; 36];
    lines[1] = 1;
    lines[4..8].copy_from_slice(&words(&[800, -200]));
    lines[35] = 1;
    let mut tables = vec![
        (b"head", head),
        (b"hhea", lines),
        (b"hmtx", words(&vec![500; letters + 1])),
        (b"maxp", most),
    ];
    tables.extend(own.iter().cloned());
    let mut out = [&kind[..], &words(&[tables.len() as i32, 0, 0, 0])].concat();
    let mut at = out.len() + 16 * tables.len();
    for (name, body) in &tables {
        out.extend([&name[..], &[0; 4], &long(at), &long(body.len())].concat());
        at += body.len().next_multiple_of(4);
    }
    for (_, mut body) in tables {
        body.resize(body.len().next_multiple_of(4), 0);
        out.extend(body);
    }
    out
}

fn drawn_font(letters: &[Vec<u8>], own: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let (mut places, mut shapes) = (long(0).to_vec(), Vec::new());
    for letter in letters {
        shapes.extend(letter);
        places.extend(long(shapes.len()));
    }
    let mut tables = vec![(b"glyf", shapes), (b"loca", places)];
    tables.extend(own.iter().cloned());
    font_file(&[0, 1, 0, 0], letters.len(), &tables)
}

fn triangle() -> Vec<u8> {
    let mut shape = words(&[1, 0, 0, 100, 100, 2, 0]);
    shape.extend([1, 1, 1]);
    shape.extend(words(&[0, 100, -50, 0, 0, 100]));
    shape.push(0);
    shape
}

fn letter_of(parts: &[i32]) -> Vec<u8> {
    let mut shape = words(&[-1, 0, 0, 100, 100]);
    for (at, part) in parts.iter().enumerate() {
        let more = if at + 1 < parts.len() { 0x20 } else { 0 };
        shape.extend(words(&[2 | more, *part, 0]));
    }
    shape
}

#[test]
fn a_letter_has_a_limited_number_of_parts() {
    let doubled: Vec<_> = (0..13)
        .map(|at| match at {
            0 => triangle(),
            _ => letter_of(&[at - 1, at - 1]),
        })
        .collect();
    let loads = [1, 5, 8, 12].map(|letter| {
        let font = drawn_font(&doubled, &[]);
        open(&font, |font| font.loads(letter, NO_SCALE)).0
    });
    assert_eq!(loads, [Some(true), Some(true), Some(true), Some(false)]);
}

#[test]
fn the_parts_of_a_letter_nest_to_a_limited_depth() {
    let nested: Vec<_> = (0..201)
        .map(|at| match at {
            0 => triangle(),
            _ => letter_of(&[at - 1]),
        })
        .collect();
    let loads = [1, 60, 200].map(|letter| {
        let font = drawn_font(&nested, &[]);
        open(&font, |font| font.loads(letter, NO_SCALE)).0
    });
    assert_eq!(loads, [Some(true), Some(true), Some(false)]);
}

#[test]
fn a_font_has_a_limited_number_of_letter_maps() {
    let maps = |count: usize| {
        let mut table = words(&[0, count as i32]);
        for _ in 0..count {
            table.extend(words(&[3, 1]));
            table.extend(long(4 + 8 * count));
        }
        table.extend(words(&[6, 12, 0, 65, 1, 1]));
        let font = drawn_font(&[triangle(), triangle()], &[(b"cmap", table)]);
        open(&font, Font::maps).0
    };
    assert_eq!([1, 20, 70].map(maps), [Some(1), Some(20), Some(64)]);
}

#[test]
fn variants_of_letters_share_only_so_much() {
    let maps = |selectors: usize| {
        let start = 10 + 11 * selectors;
        let mut table = words(&[0, 1, 0, 5]);
        table.extend(long(12));
        table.extend(words(&[14]));
        table.extend(long(start + 4 + 4 * 1000));
        table.extend(long(selectors));
        for at in 0..selectors {
            table.extend(&long(0xfe00 + at)[1..]);
            table.extend([long(start), long(0)].concat());
        }
        table.extend(long(1000));
        table.extend((0..1000).flat_map(|at| long((0x4e00 + at) << 8)));
        let font = drawn_font(&[triangle(), triangle()], &[(b"cmap", table)]);
        open(&font, Font::maps).0
    };
    assert_eq!([1, 16, 300].map(maps), [Some(1), Some(1), Some(0)]);
}

#[test]
fn the_steps_of_a_font_program_have_one_limit() {
    let loads = |rounds: u8| {
        let mut program = vec![0xb0, 0, 0x2c, 0xb0, 0, 0x58];
        program.extend([0x21].repeat(200_000));
        program.extend([0x59, 0x2d]);
        let start = vec![0xb1, rounds, 0, 0x2a];
        let own = [(b"fpgm", program), (b"prep", start)];
        let font = drawn_font(&[triangle(), triangle()], &own);
        open(&font, |font| font.loads(1, 0)).0
    };
    assert_eq!(
        [1, 40, 100].map(loads),
        [Some(true), Some(true), Some(false)]
    );
}

fn place(number: usize) -> Vec<u8> {
    [&[29][..], &long(number)].concat()
}

#[test]
fn the_variations_of_a_font_share_only_so_much() {
    let handed_out = |shares: usize| {
        let one = [&long(1)[..], &[1, 1, 2, 0]].concat();
        let top = 5 + 6 + 6 + 7;
        let letters = top + 4;
        let list = letters + one.len();
        let store = list + one.len();
        let mut table = vec![2, 0, 5, 0, (top - 5) as u8];
        table.extend([place(letters), vec![17]].concat());
        table.extend([place(store), vec![24]].concat());
        table.extend([place(list), vec![12, 36]].concat());
        table.extend([&long(0)[..], &one, &one].concat());
        let regions = 8 + 4 * shares;
        table.extend(words(&[0, 1]));
        table.extend(long(regions));
        table.extend(words(&[shares as i32]));
        table.extend(long(regions + 10).repeat(shares));
        table.extend(words(&[1, 1, 0, 0, 0, 0, 0, 60_000]));
        table.extend(vec![0; 120_000]);
        open(&font_file(b"OTTO", 1, &[(b"CFF2", table)]), |_| ()).1
    };
    let (one, many) = (handed_out(1), handed_out(100));
    assert!((240_000..2_000_000).contains(&one), "{one}");
    assert!(many < 2_000_000, "{many}");
}

#[test]
fn the_dictionaries_of_a_font_share_only_so_much() {
    let opened = |shares: usize| {
        let one = "%ADOBeginFontDict\n/SubrMapOffset 8 def /SDBytes 4 def /SubrCount 1 def\n\
/Private 8 dict dup begin /lenIV -1 def end\n%ADOEndFontDict\n";
        let mut font = format!(
            "%!PS-Adobe-3.0 Resource-CIDFont\n/CIDFontName /Shared def\n/CIDMapOffset 0 def \
/FDBytes 1 def /GDBytes 3 def /CIDCount 1 def\n/FDArray {shares} array\n{}\
(Binary) 1048592 StartData ",
            one.repeat(shares)
        )
        .into_bytes();
        font.extend([long(0), long(16), long(16), long(16 + (1 << 20))].concat());
        font.extend(vec![0; 1 << 20]);
        let (font, handed_out) = open(&font, |_| ());
        (font.is_some(), handed_out >> 20)
    };
    let (few, many) = (opened(3), opened(30));
    assert!(few.0 && (3..6).contains(&few.1), "{few:?}");
    assert!(!many.0 && many.1 < 20, "{many:?}");
}

fn hidden(bytes: &[u8], mut key: u16) -> Vec<u8> {
    let four = b"\xff\xff\xff\xff";
    four.iter()
        .chain(bytes)
        .map(|byte| {
            let byte = byte ^ (key >> 8) as u8;
            key = (u16::from(byte).wrapping_add(key)).wrapping_mul(52845);
            key = key.wrapping_add(22719);
            byte
        })
        .collect()
}

fn letter_a(shared: &[Vec<u8>], letter: &[u8]) -> Vec<u8> {
    let part = |before: &str, body: &[u8], after: &str| {
        let body = hidden(body, 4330);
        let before = format!("{before} {} RD ", body.len());
        [before.as_bytes(), &body, after.as_bytes()].concat()
    };
    let mut private = b"dup /Private 8 dict dup begin\n/RD {string currentfile exch \
readstring pop} executeonly def\n/ND {def} executeonly def\n/NP {put} executeonly def\n"
        .to_vec();
    private.extend(format!("/lenIV 4 def\n/Subrs {} array\n", shared.len()).bytes());
    for (at, body) in shared.iter().enumerate() {
        private.extend(part(&format!("dup {at}"), body, " NP\n"));
    }
    private.extend(b"ND\n2 index /CharStrings 2 dict dup begin\n");
    private.extend(part("/.notdef", &[139, 139, 13, 14], " ND\n"));
    private.extend(part("/A", letter, " ND\n"));
    private.extend(b"end\nend\nreadonly put\nnoaccess put\ndup/FontName get exch definefont pop\n");
    private.extend(b"mark currentfile closefile\n");
    let clear = b"%!PS-AdobeFont-1.0: Steps 1\n12 dict begin\n/FontName /Steps def\n\
/FontType 1 def\n/FontMatrix [0.001 0 0 0.001 0 0] readonly def\n\
/Encoding StandardEncoding def\n/FontBBox {0 0 1000 1000} readonly def\n\
currentdict end\ncurrentfile eexec\n";
    [&clear[..], &hidden(&private, 55665)].concat()
}

#[test]
fn a_width_is_found_within_a_limited_number_of_steps() {
    let width = |levels: u8| {
        let mut shared: Vec<_> = (1..=levels)
            .map(|at| [[139 + at, 10].repeat(8), vec![11]].concat())
            .collect();
        shared.push(vec![11]);
        let letter = [139, 10, 139, 248, 136, 13, 14];
        open(&letter_a(&shared, &letter), |font| font.width(c"A")).0
    };
    assert_eq!([0, 2, 5].map(width), [Some(500), Some(500), Some(0)]);
}

#[test]
fn all_steps_of_a_letter_are_counted() {
    let loads = |calls: usize| {
        let mut shared = vec![5; 10_000];
        shared.push(11);
        let start = [139, 248, 136, 13];
        let letter = [&start[..], &[139, 10].repeat(calls), &[14]].concat();
        let font = letter_a(&[shared], &letter);
        open(&font, |font| font.loads(1, NO_SCALE)).0
    };
    assert_eq!(
        [1, 500, 1200].map(loads),
        [Some(true), Some(true), Some(false)]
    );
}
