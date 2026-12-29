use mupdf::{Matrix, Page, pdf::PdfDocument};
use std::fmt::Write;

use crate::common::{assemble_pdf, stream_object};
use crate::random::Rng;

fn drawn(page: &Page) -> Vec<u8> {
    let picture = page.to_pixmap(&Matrix::IDENTITY).unwrap();
    picture.samples().to_vec()
}

/// The first page of a file with these contents.
fn drawn_with(content: &[u8]) -> Vec<u8> {
    let pdf = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << \
          /Font << /F1 5 0 R >> /ExtGState << /Half << /ca 0.5 >> >> \
          /Shading << /Fade 6 0 R >> >> >>"
            .to_vec(),
        stream_object("", content),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [100 100 500 700] /Function << \
          /FunctionType 2 /Domain [0 1] /C0 [1 0.9 0.8] /C1 [0.1 0.3 0.7] /N 1 >> >>"
            .to_vec(),
    ]);
    let doc = PdfDocument::from_bytes(&pdf).unwrap();
    drawn(&doc.load_page(0).unwrap())
}

fn nested_clips(wide: usize, times: usize) -> Vec<u8> {
    let around = "q -900 -800 m 2000 -900 l 1800 2000 l -700 1900 l h W n\n".repeat(wide);
    let outer = "q 40 60 m 560 130 l 500 740 l 90 650 l h W n\n".repeat(times);
    let inner = "q 100 100 m 500 200 420 600 120 610 c h 200 220 90 130 re W* n\n".repeat(times);
    let end = "Q\n".repeat(times);
    let paint = "/Fade sh /Half gs 0 0.5 0 rg 90 90 400 200 re f \
        BT /F1 90 Tf 80 400 Td (Clipped) Tj ET q 180 400 100 100 re W n 1 0 0 rg 0 0 612 792 re f Q";
    format!(
        "{around}{outer}{inner}q {paint} Q\n{end}q 0.9 0.4 0.1 rg 0 250 612 90 re f Q \
         {inner}{end}{end}0 0 60 792 re f 30 g 9 w 70 0 m 70 792 l S"
    )
    .into_bytes()
}

#[test]
fn many_clips_inside_one_another_look_like_one() {
    let draw = |wide, times| drawn_with(&nested_clips(wide, times));
    let (once, often) = (draw(0, 1), draw(32, 40));
    let furthest = (once.iter().zip(&often)).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(furthest <= Some(16), "a sample moved by {furthest:?}");
}

#[test]
fn edges_that_cross_many_others_stay_in_order() {
    let mut seed = 1_u32;
    let mut random = |below: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 8) % below
    };
    let triangles = (0..300)
        .map(|_| {
            let mut point = || format!("{}.{} {}.5", random(700), random(10), random(900));
            format!("{} m {} l {} l h\n", point(), point(), point())
        })
        .collect::<String>();
    let inside = drawn_with(format!("{triangles} f*").as_bytes());
    let outside = drawn_with(format!("0 0 612 792 re {triangles} f*").as_bytes());
    let sums = (inside.iter().zip(&outside)).map(|(a, b)| u16::from(*a) + u16::from(*b));
    assert_eq!(sums.filter(|sum| sum.abs_diff(255) > 2).count(), 0);
}

#[test]
fn a_number_means_the_same_however_it_is_written() {
    let draw = |content: &str| drawn_with(content.as_bytes());
    let plain = draw("0 g 10.25 20 m -7 300.125 l 400.5 0.5 l f");
    for content in [
        "0 g 10.25000000000000000000 +20 m -7. 300.125 l 400.5 .5 l f",
        "0 g 0010.25 0000000000000000000000000020 m --7 300.1250 l 400.500000000000001 0.5 l f",
        "-0 g 10.25 20.0 m -007.000 300.125 l%\n400.5\n0.5 l f",
        "-.0 g 10.25 20 m[]0 d -7 300.125 l 400.5 0.5 l f",
    ] {
        assert!(draw(content) == plain, "{content}");
    }
}

fn deep_tree(levels: usize, deepest: &str) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 3 0 R >>".to_vec(),
        format!(
            "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 90 60] >>",
            levels + 2
        )
        .into_bytes(),
    ];
    for level in 0..levels {
        let parent = match level {
            0 => String::new(),
            _ => format!("/Parent {} 0 R", level + 2),
        };
        let kid = match level + 1 == levels {
            true => deepest.to_owned(),
            false => format!("{} 0 R", level + 4),
        };
        objects.push(format!("<< /Type /Pages {parent} /Count 1 /Kids [{kid}] >>").into_bytes());
    }
    assemble_pdf(&objects)
}

#[test]
fn a_deep_page_tree_opens_and_a_circular_one_is_refused() {
    for levels in [3, 200, 3000] {
        let doc = PdfDocument::from_bytes(&deep_tree(levels, "2 0 R")).unwrap();
        assert_eq!(doc.page_count().unwrap(), 1);
        assert_eq!(doc.load_page(0).unwrap().bounds().unwrap().width(), 90.0);
    }
    for levels in [1, 300] {
        let doc = PdfDocument::from_bytes(&deep_tree(levels, "3 0 R")).unwrap();
        assert!(doc.load_page(0).is_err());
    }
}

#[test]
fn pages_deep_in_the_tree_are_the_ones_asked_for() {
    const PAGES: usize = 3000;
    let mut rng = Rng::new(8);
    let mut numbers: Vec<usize> = (10..10 + 2 * PAGES).collect();
    for i in (1..numbers.len()).rev() {
        numbers.swap(i, rng.usize(i + 1));
    }
    let (nodes, pages) = numbers.split_at(PAGES);
    let mut objects = vec![(1, format!("<< /Type /Catalog /Pages {} 0 R >>", nodes[0]))];
    let mut boxes = Vec::new();
    let (mut size, mut turn) = ((100, 200), 0);
    for i in 0..PAGES {
        let mut own = String::new();
        if i == 0 || rng.usize(300) == 0 {
            size = (100 + rng.usize(300), 200 + rng.usize(300));
            let _ = write!(own, "/MediaBox [0 0 {} {}] ", size.0, size.1);
        }
        if rng.usize(500) == 0 {
            turn = 90 * rng.usize(4);
            let _ = write!(own, "/Rotate {turn} ");
        }
        if i == 0 {
            own.push_str("/Resources << /ExtGState << /G << /ca 0.5 >> >> >> ");
        } else {
            let _ = write!(own, "/Parent {} 0 R ", nodes[i - 1]);
        }
        let next = nodes
            .get(i + 1)
            .map(|n| format!("{n} 0 R"))
            .unwrap_or_default();
        objects.push((
            nodes[i],
            format!(
                "<< /Type /Pages /Kids [{} 0 R {next}] /Count {} {own}>>",
                pages[i],
                PAGES - i
            ),
        ));
        objects.push((
            pages[i],
            format!("<< /Type /Page /Parent {} 0 R /Contents 2 0 R >>", nodes[i]),
        ));
        boxes.push(if turn % 180 == 0 {
            size
        } else {
            (size.1, size.0)
        });
    }

    let mut pdf = b"%PDF-1.5\n".to_vec();
    let mut table = vec![[0_u8; 6]; 20 + 2 * PAGES];
    let place = |kind: u8, at: usize, index: usize| {
        let at = (at as u32).to_be_bytes();
        [kind, at[1], at[2], at[3], (index >> 8) as u8, index as u8]
    };
    let mut add = |pdf: &mut Vec<u8>, number: usize, body: &[u8]| {
        table[number] = place(1, pdf.len(), 0);
        pdf.extend(format!("{number} 0 obj\n").into_bytes());
        pdf.extend(body);
        pdf.extend(b"\nendobj\n");
    };
    add(&mut pdf, 2, &stream_object("", b"/G gs 0 g 0 0 50 50 re f"));
    let mut homes = Vec::new();
    for (k, part) in objects.chunks(objects.len().div_ceil(6)).enumerate() {
        let (mut front, mut bodies) = (String::new(), String::new());
        for (index, (number, body)) in part.iter().enumerate() {
            let _ = write!(front, "{number} {} ", bodies.len());
            let _ = writeln!(bodies, "{body}");
            homes.push((*number, 3 + k, index));
        }
        let dict = format!("/Type /ObjStm /N {} /First {}", part.len(), front.len());
        add(
            &mut pdf,
            3 + k,
            &stream_object(&dict, (front + &bodies).as_bytes()),
        );
    }
    for (number, home, index) in homes {
        table[number] = place(2, home, index);
    }
    let at = pdf.len();
    table[9] = place(1, at, 0);
    let dict = format!("/Type /XRef /Size {} /W [1 3 2] /Root 1 0 R", table.len());
    pdf.extend(b"9 0 obj\n");
    pdf.extend(stream_object(&dict, table.as_flattened()));
    pdf.extend(format!("\nendobj\nstartxref\n{at}\n%%EOF\n").into_bytes());

    let doc = PdfDocument::from_bytes(&pdf).unwrap();
    assert_eq!(doc.page_count().unwrap() as usize, PAGES);
    for i in [0, 1, 40, 700, 1499, 2998, 2999, 3] {
        let page = doc.load_pdf_page(i as i32).unwrap();
        let bounds = page.bounds().unwrap();
        assert_eq!(
            (bounds.width() as usize, bounds.height() as usize),
            boxes[i],
            "page {i}"
        );
        assert!(
            drawn(&page).contains(&127) || drawn(&page).contains(&128),
            "page {i}"
        );
        assert!(!drawn(&page).contains(&0), "page {i}");
    }
}
