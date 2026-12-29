//! Printing: the print box, and pages drawn on a printer.

use crate::{Wide, bitmap, clipboard::bytes_of, io_error};
use std::io;
use std::panic::resume_unwind;
use std::thread::{Builder, ScopedJoinHandle};
use windows::Win32::Foundation::{ERROR_CANCELLED, GetLastError, GlobalFree, HWND};
use windows::Win32::Graphics::Gdi::{
    BITMAPINFOHEADER, CreateDCW, DEVMODEW, DIB_RGB_COLORS, DM_ORIENTATION, DM_OUT_BUFFER,
    DMORIENT_LANDSCAPE, DMORIENT_PORTRAIT, DeleteDC, GetDeviceCaps, HALFTONE, HDC, HORZRES,
    LOGPIXELSX, LOGPIXELSY, RGBQUAD, ResetDCW, SRCCOPY, SetStretchBltMode, StretchDIBits, VERTRES,
};
use windows::Win32::Graphics::Printing::{
    ClosePrinter, DocumentPropertiesW, OpenPrinterW, PRINTER_HANDLE,
};
use windows::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::Controls::Dialogs::{
    PD_HIDEPRINTTOFILE, PD_NOCURRENTPAGE, PD_NOSELECTION, PD_PAGENUMS, PD_RESULT_PRINT,
    PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGEXW, PRINTPAGERANGE, PrintDlgExW,
    START_PAGE_GENERAL,
};
use windows::core::{PCWSTR, w};

/// The most dots to an inch of paper pages are drawn at: sharp, at a few
/// tens of megabytes a page.
const MOST_DOTS: f32 = 300.;
const MOST_RANGES: usize = 16;

/// A printer ready to draw on.
pub struct Printer {
    canvas: HDC,
    /// Its settings, in the driver's own form.
    settings: Vec<u8>,
    /// Whether the reader chose it, and is there to change their mind.
    chosen: bool,
}

impl Drop for Printer {
    fn drop(&mut self) {
        // SAFETY: made for us and given back once.
        let _ = unsafe { DeleteDC(self.canvas) };
    }
}

/// Why nothing, or not all, was printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// Windows did not take the job.
    NotStarted,
    /// The printer stopped part way.
    Stopped,
    /// A page could not be drawn.
    Page(String),
}

/// Asks which printer and pages, in front of `window`. Pages count from
/// zero; nothing when the reader changed their mind.
pub fn ask(window: usize, count: u32) -> io::Result<Option<(Printer, Vec<usize>)>> {
    let mut ranges = [PRINTPAGERANGE::default(); MOST_RANGES];
    ranges[0] = PRINTPAGERANGE {
        nFromPage: 1,
        nToPage: count,
    };
    let mut about = PRINTDLGEXW {
        lStructSize: size_of::<PRINTDLGEXW>() as u32,
        hwndOwner: HWND(window as *mut _),
        Flags: PD_RETURNDC
            | PD_NOSELECTION
            | PD_NOCURRENTPAGE
            | PD_HIDEPRINTTOFILE
            | PD_USEDEVMODECOPIESANDCOLLATE,
        nPageRanges: 1,
        nMaxPageRanges: MOST_RANGES as u32,
        lpPageRanges: ranges.as_mut_ptr(),
        nMinPage: 1,
        nMaxPage: count,
        nCopies: 1,
        nStartPage: START_PAGE_GENERAL,
        ..Default::default()
    };
    // SAFETY: the record and ranges live through the call; what it hands
    // back is copied or kept, and freed once.
    let printer = unsafe {
        let _ = OleInitialize(None);
        PrintDlgExW(&mut about).map_err(io_error)?;
        let settings = if about.hDevMode.is_invalid() {
            None
        } else {
            bytes_of(about.hDevMode)
        };
        let _ = GlobalFree(Some(about.hDevMode));
        let _ = GlobalFree(Some(about.hDevNames));
        (!about.hDC.is_invalid()).then(|| Printer {
            canvas: about.hDC,
            settings: settings.unwrap_or_default(),
            chosen: true,
        })
    };
    if about.dwResultAction != PD_RESULT_PRINT {
        return Ok(None);
    }
    let chosen: Vec<(u32, u32)> = if about.Flags.0 & PD_PAGENUMS.0 != 0 {
        ranges[..about.nPageRanges as usize]
            .iter()
            .map(|range| (range.nFromPage, range.nToPage))
            .collect()
    } else {
        vec![(1, count)]
    };
    Ok(printer.map(|printer| (printer, pages_in(&chosen, count))))
}

/// The pages, from zero, in ranges that count from one, in their order.
fn pages_in(ranges: &[(u32, u32)], count: u32) -> Vec<usize> {
    ranges
        .iter()
        .flat_map(|&(from, to)| from.min(to).max(1)..=from.max(to).min(count))
        .map(|page| page as usize - 1)
        .collect()
}

/// A printer by its name, with its own settings.
pub fn named(name: &str) -> Option<Printer> {
    let name = Wide::new(name);
    // SAFETY: the settings get the room the driver asks for, and the
    // printer is let go again.
    unsafe {
        let mut settings = Vec::new();
        let mut printer = PRINTER_HANDLE::default();
        if OpenPrinterW(name.as_ptr(), &mut printer, None).is_ok() {
            let size = DocumentPropertiesW(None, printer, name.as_ptr(), None, None, 0);
            if size > 0 {
                // Whole numbers, so the record sits as it should.
                let mut room = vec![0u64; (size as usize).div_ceil(8)];
                let mode = room.as_mut_ptr().cast::<DEVMODEW>();
                let got = DocumentPropertiesW(
                    None,
                    printer,
                    name.as_ptr(),
                    Some(mode),
                    None,
                    DM_OUT_BUFFER.0,
                );
                if got >= 0 {
                    settings =
                        std::slice::from_raw_parts(room.as_ptr().cast(), size as usize).to_vec();
                }
            }
            let _ = ClosePrinter(printer);
        }
        let canvas = CreateDCW(w!("WINSPOOL"), name.as_ptr(), PCWSTR::null(), None);
        (!canvas.is_invalid()).then_some(Printer {
            canvas,
            settings,
            chosen: false,
        })
    }
}

/// Where a page goes in the room a sheet has, keeping its shape: left,
/// top, width, height. `dots` are the printer's to the inch, across and
/// down, which some printers have more of one way.
fn fit(
    (width, height): (f32, f32),
    room: (i32, i32),
    (across, down): (f32, f32),
) -> (i32, i32, i32, i32) {
    let scale = (room.0 as f32 / across / width).min(room.1 as f32 / down / height);
    let (w, h) = (
        (width * scale * across).round() as i32,
        (height * scale * down).round() as i32,
    );
    ((room.0 - w) / 2, (room.1 - h) / 2, w, h)
}

/// A page drawn for the printer, on white, rows from the top.
struct Sheet {
    across: i32,
    down: i32,
    /// A page without color holds one byte a dot instead of four: less for
    /// the printer to wait for, most of all on a network.
    gray: bool,
    pixels: Vec<u8>,
}

/// How `Sheet` holds its dots, for Windows: 256 grays, or blue, green, red.
#[repr(C)]
struct Kind {
    header: BITMAPINFOHEADER,
    grays: [RGBQUAD; 256],
}

impl Sheet {
    /// From red, green, blue and how solid.
    fn new((across, down, mut rgba): (u32, u32, Vec<u8>)) -> Self {
        let over = |c: u8, a: u8| {
            ((u16::from(c) * u16::from(a) + 255 * (255 - u16::from(a)) + 127) / 255) as u8
        };
        let pixels = rgba.as_chunks_mut::<4>().0;
        for pixel in &mut *pixels {
            let [r, g, b, a] = *pixel;
            *pixel = [over(b, a), over(g, a), over(r, a), 0];
        }
        let gray = pixels.chunks(across.max(1) as usize).all(|row| {
            let color = |all, [b, g, r, _]: &[u8; 4]| all | (b ^ g) | (g ^ r);
            row.iter().fold(0, color) == 0
        });
        if gray {
            // Rows begin at every fourth byte.
            let row = across.next_multiple_of(4) as usize;
            let mut packed = vec![255; row * down as usize];
            let rows = pixels.chunks_exact(across.max(1) as usize);
            for (to, from) in packed.chunks_exact_mut(row.max(1)).zip(rows) {
                for (to, from) in to.iter_mut().zip(from) {
                    *to = from[0];
                }
            }
            rgba = packed;
        }
        Self {
            across: across as i32,
            down: down as i32,
            gray,
            pixels: rgba,
        }
    }

    /// Whether Windows took it, for this place on `canvas`.
    unsafe fn put(&self, canvas: HDC, (x, y, w, h): (i32, i32, i32, i32)) -> bool {
        let mut kind = Kind {
            header: bitmap::header(self.across, self.down).bmiHeader,
            grays: std::array::from_fn(|level| {
                let level = level as u8;
                RGBQUAD {
                    rgbBlue: level,
                    rgbGreen: level,
                    rgbRed: level,
                    rgbReserved: 0,
                }
            }),
        };
        if self.gray {
            kind.header.biBitCount = 8;
        }
        // SAFETY: the dots and how they are held live through the call.
        unsafe {
            SetStretchBltMode(canvas, HALFTONE);
            StretchDIBits(
                canvas,
                x,
                y,
                w,
                h,
                0,
                0,
                self.across,
                self.down,
                Some(self.pixels.as_ptr().cast()),
                (&raw const kind).cast(),
                DIB_RGB_COLORS,
                SRCCOPY,
            ) > 0
        }
    }
}

/// The page whose turn comes next: read, or being drawn already while the
/// printer takes the one before.
enum Coming<'scope, P> {
    Read(P),
    Drawn(ScopedJoinHandle<'scope, Result<Sheet, String>>),
}

impl Printer {
    /// Turns the sheet to a page's own way round.
    unsafe fn turn(&mut self, landscape: bool) {
        if self.settings.len() < size_of::<DEVMODEW>() {
            return;
        }
        let mut room = vec![0u64; self.settings.len().div_ceil(8)];
        // SAFETY: the driver's record, copied to where it sits as it
        // should, changed and copied back.
        unsafe {
            let bytes = room.as_mut_ptr().cast::<u8>();
            std::ptr::copy_nonoverlapping(self.settings.as_ptr(), bytes, self.settings.len());
            let mode = room.as_mut_ptr().cast::<DEVMODEW>();
            let way = if landscape {
                DMORIENT_LANDSCAPE
            } else {
                DMORIENT_PORTRAIT
            };
            let now = &mut (*mode).Anonymous1.Anonymous1.dmOrientation;
            if (*mode).dmFields.0 & DM_ORIENTATION.0 == 0 || *now == way as i16 {
                return;
            }
            *now = way as i16;
            ResetDCW(self.canvas, mode);
            std::ptr::copy_nonoverlapping(
                bytes.cast_const(),
                self.settings.as_mut_ptr(),
                self.settings.len(),
            );
        }
    }

    /// Where a page of this many points goes on the sheet as it is turned
    /// now, and at how many pixels to the point it is drawn: as fine as the
    /// sheet shows it, for a photo's own page can be a yard wide.
    fn place(&self, size: (f32, f32)) -> ((i32, i32, i32, i32), f32) {
        // SAFETY: only asks about the canvas, which is ours.
        let can = |what| unsafe { GetDeviceCaps(Some(self.canvas), what) };
        let dots = (can(LOGPIXELSX) as f32, can(LOGPIXELSY) as f32);
        let place = fit(size, (can(HORZRES), can(VERTRES)), dots);
        let sharpness = dots.0.min(dots.1).clamp(72., MOST_DOTS);
        (place, place.2 as f32 / dots.0 * sharpness / size.0)
    }

    /// Prints `pages`. Each is opened by `open`, which also gives its size in
    /// points, and drawn by `draw` at so many pixels to the point, on a
    /// thread with room for `stack` while the printer takes the page before
    /// it. Returns once Windows has the whole job, or the reader
    /// called it off where a printer that makes files asks for a name.
    pub fn print<P>(
        mut self,
        title: &str,
        pages: &[usize],
        stack: usize,
        open: impl Fn(usize) -> Result<((f32, f32), P), String>,
        draw: impl Fn(P, f32) -> Result<(u32, u32, Vec<u8>), String> + Sync,
    ) -> Result<(), Trouble>
    where
        P: Send,
    {
        let title = Wide::new(title);
        let about = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: title.as_ptr(),
            ..Default::default()
        };
        // SAFETY: the calls follow the order printing goes in, and each
        // picture lives through the call that draws it.
        unsafe {
            if StartDocW(self.canvas, &about) <= 0 {
                return if self.chosen && GetLastError() == ERROR_CANCELLED {
                    Ok(())
                } else {
                    Err(Trouble::NotStarted)
                };
            }
            let draw = |page, scale| draw(page, scale).map(Sheet::new);
            let sent = std::thread::scope(|scope| {
                let mut pages = pages.iter().map(|&page| open(page));
                let mut coming = pages
                    .next()
                    .map(|page| page.map(|(size, page)| (size, Coming::Read(page))));
                while let Some(page) = coming {
                    let (size, page) = page.map_err(Trouble::Page)?;
                    let landscape = size.0 > size.1;
                    self.turn(landscape);
                    let (place, scale) = self.place(size);
                    let sheet = match page {
                        Coming::Read(page) => draw(page, scale),
                        Coming::Drawn(thread) => {
                            thread.join().unwrap_or_else(|panic| resume_unwind(panic))
                        }
                    }
                    .map_err(Trouble::Page)?;
                    coming = pages.next().map(|page| {
                        let (size, page) = page?;
                        // Another way round, the sheet may have other room.
                        if (size.0 > size.1) != landscape {
                            return Ok((size, Coming::Read(page)));
                        }
                        let (_, scale) = self.place(size);
                        let thread = Builder::new()
                            .stack_size(stack)
                            .spawn_scoped(scope, move || draw(page, scale))
                            .map_err(|error| error.to_string())?;
                        Ok((size, Coming::Drawn(thread)))
                    });
                    if StartPage(self.canvas) <= 0
                        || !sheet.put(self.canvas, place)
                        || EndPage(self.canvas) <= 0
                    {
                        return Err(Trouble::Stopped);
                    }
                }
                Ok(())
            });
            if sent.is_err() {
                AbortDoc(self.canvas);
                return sent;
            }
            if EndDoc(self.canvas) <= 0 {
                return Err(Trouble::Stopped);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteObject, GetPixel, SelectObject};

    #[test]
    fn chosen_ranges_become_pages_in_order() {
        assert_eq!(pages_in(&[(1, 3)], 10), [0, 1, 2]);
        assert_eq!(pages_in(&[(5, 5), (3, 2)], 10), [4, 1, 2]);
        assert_eq!(pages_in(&[(8, 20)], 10), [7, 8, 9]);
    }

    #[test]
    fn a_page_keeps_its_shape_in_the_middle_of_the_sheet() {
        // Letter on a sheet of A4's shape is as wide as it can be.
        let (x, y, width, height) = fit((612., 792.), (4800, 7000), (600., 600.));
        assert_eq!((x, width), (0, 4800));
        assert!(height <= 7000 && y * 2 + height == 7000);
        // A printer with twice the dots down as across.
        let sheet = fit((612., 792.), (2400, 6600), (300., 600.));
        assert_eq!(sheet, (0, 194, 2400, 6212));
    }

    #[test]
    fn clear_parts_print_white() {
        let sheet = Sheet::new((2, 1, vec![10, 20, 30, 255, 0, 0, 0, 0]));
        assert!(!sheet.gray);
        assert_eq!(sheet.pixels, [30, 20, 10, 0, 255, 255, 255, 0]);
    }

    #[test]
    fn a_page_without_color_prints_the_same_in_a_quarter_of_the_room() {
        // Three by two, so that a row does not end on a fourth byte.
        let grays = [0, 90, 255, 128, 7, 200];
        let page: Vec<u8> = grays.iter().flat_map(|&g| [g, g, g, 255]).collect();
        let gray = Sheet::new((3, 2, page.clone()));
        assert!(gray.gray);
        assert_eq!(gray.pixels, [0, 90, 255, 255, 128, 7, 200, 255]);
        let color = Sheet {
            gray: false,
            pixels: page,
            ..gray
        };
        assert_eq!(on_canvas(&gray), grays);
        assert_eq!(on_canvas(&color), grays);
    }

    /// The reds of three by two dots.
    fn on_canvas(sheet: &Sheet) -> Vec<u8> {
        // SAFETY: a canvas of our own in memory, given back at the end.
        unsafe {
            let canvas = CreateCompatibleDC(None);
            let paper = bitmap::from_rgba(3, 2, &[255; 3 * 2 * 4]).unwrap();
            let before = SelectObject(canvas, paper.into());
            assert!(sheet.put(canvas, (0, 0, 3, 2)));
            let row = (0..6)
                .map(|i| GetPixel(canvas, i % 3, i / 3).0 as u8)
                .collect();
            SelectObject(canvas, before);
            let _ = DeleteObject(paper.into());
            let _ = DeleteDC(canvas);
            row
        }
    }
}
