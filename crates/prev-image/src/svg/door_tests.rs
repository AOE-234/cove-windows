use super::*;
use crate::svg::{Svg, xml::document};
use usvg::{Limits, Most, Node, Paint};

fn drawing(content: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">{content}</svg>"#)
}

fn within(content: &str, most: Most) -> (Result<Tree, DecodeError>, [u64; 4]) {
    let xml = drawing(content);
    let limits = Limits::new(most);
    let options = Options {
        image_href_resolver: embedded_only(),
        limits: limits.clone(),
        ..Options::default()
    };
    let tree = read(&document(&xml).unwrap(), &options);
    (tree, limits.used())
}

fn used(content: &str) -> [u64; 4] {
    let (tree, used) = within(content, Most::default());
    tree.unwrap();
    used
}

/// It opens with just what it uses, and not with one less.
fn refused_below(content: &str, limit: fn(&mut Most) -> &mut u64, needs: u64) {
    let mut most = Most::default();
    *limit(&mut most) = needs;
    within(content, most).0.unwrap();
    *limit(&mut most) = needs - 1;
    assert_eq!(within(content, most).0.err(), Some(too_large()));
}

fn repeated(count: usize, one: impl Fn(usize) -> String) -> String {
    (0..count).map(one).collect()
}

fn too_large_for_all(content: &str) -> bool {
    Svg::parse(drawing(content).as_bytes()).err() == Some(too_large())
}

#[test]
fn a_long_chain_or_a_ring_of_links_is_refused() {
    let clips = |count| {
        let chain = repeated(count, |n| {
            format!(
                r##"<clipPath id="c{n}" clip-path="url(#c{})"><path d="M0 0h9v9z"/></clipPath>"##,
                n + 1
            )
        });
        format!(r##"{chain}<path clip-path="url(#c0)" d="M0 0h50v50z"/>"##)
    };
    let [.., seven] = used(&clips(7));
    let [.., nine] = used(&clips(9));
    assert!(nine >= seven + 2, "{seven} {nine}");
    refused_below(&clips(9), |most| &mut most.depth, nine);

    let ring = r##"<mask id="a"><path fill="url(#b)" d="M0 0h9v9z"/></mask>
        <pattern id="b" width="9" height="9" patternUnits="userSpaceOnUse"><path mask="url(#a)" d="M0 0h9v9z"/></pattern>
        <path mask="url(#a)" d="M0 0h50v50z"/>"##;
    let small = Most {
        depth: 24,
        ..Most::default()
    };
    assert_eq!(within(ring, small).0.err(), Some(too_large()));

    let inside = |levels: usize| {
        format!(
            "{}<path d='M0 0h9v9z'/>{}",
            "<g opacity='.5'>".repeat(levels),
            "</g>".repeat(levels)
        )
    };
    assert!(too_large_for_all(&inside(1030)));
    assert!(!too_large_for_all(&inside(100)));
}

#[test]
fn a_color_is_looked_for_through_64_gradients() {
    let fill = |count| {
        let chain = repeated(count, |n| {
            format!(r##"<linearGradient id="g{n}" href="#g{}"/>"##, n + 1)
        });
        let end = r#"<stop stop-color="red"/><stop offset="1" stop-color="blue"/>"#;
        let content = format!(
            r##"{chain}<linearGradient id="g{count}">{end}</linearGradient><path fill="url(#g0)" d="M0 0h50v50z"/>"##
        );
        let tree = within(&content, Most::default()).0.unwrap();
        tree.linear_gradients().len()
    };
    assert_eq!(fill(20), 1);
    assert_eq!(fill(70), 0);
}

#[test]
fn copies_and_searches_are_counted() {
    let dots = repeated(10, |n| format!(r#"<path d="M{n} 0h1v1z"/>"#));
    let shapes = repeated(10, |n| {
        format!(
            r##"<rect x="{n}" width="{}" height="5" fill="url(#p)"/>"##,
            n + 5
        )
    });
    let copies = format!(
        r##"<pattern id="p" width=".5" height=".5" patternContentUnits="objectBoundingBox">{dots}</pattern>{shapes}"##
    );
    let [parts, bytes, ..] = used(&copies);
    assert!(parts >= 100 && bytes >= parts * 400, "{parts} {bytes}");
    refused_below(&copies, |most| &mut most.bytes, bytes);

    let groups = format!("{}{dots}{}", "<g>".repeat(20), "</g>".repeat(20));
    let searches = format!("<style>.a .b .c{{fill:red}}g path{{fill:red}}</style>{groups}");
    let [_, _, steps, _] = used(&searches);
    refused_below(&searches, |most| &mut most.steps, steps);
}

#[test]
fn style_rules_that_multiply_are_refused() {
    let rule = |names: usize, values: usize| {
        let names = repeated(names, |n| format!(".n{n},"));
        let values = "fill:red;".repeat(values);
        format!("<style>{names}.z{{{values}}}</style><path class='n1' d='M0 0h9v9z'/>")
    };
    assert!(!too_large_for_all(&rule(100, 100)));
    assert!(too_large_for_all(&rule(1001, 1000)));
    let neighbors = |count| format!("<style>{}g{{fill:red}}</style><g/>", "g+".repeat(count));
    assert!(!too_large_for_all(&neighbors(100)));
    assert!(too_large_for_all(&neighbors(1100)));
}

#[test]
fn a_part_the_reader_cannot_take_gives_an_error() {
    let bad = drawing(r#"<path transform-origin="-" transform="scale(2)" d="M0 0h9v9z"/>"#);
    let answer = Svg::parse(bad.as_bytes());
    assert!(matches!(answer, Err(DecodeError::Invalid(_))), "{answer:?}");

    let order = |order: &str| {
        let content = format!(
            r##"<filter id="f"><feConvolveMatrix order="{order}" kernelMatrix="1 1 1 1 1 1 1 1 1"/></filter><rect width="50" height="50" fill="red" filter="url(#f)"/>"##
        );
        Svg::parse(drawing(&content).as_bytes()).unwrap().render(1.)
    };
    assert!(order("3 3").unwrap().pixels.contains(&255));
    assert!(order("65536 65536").is_ok());
}

#[test]
fn numbers_beyond_any_drawing_are_refused() {
    let round = |radius: &str| format!(r#"<path d="M0 0A{radius} {radius} 0 0 1 9 9"/>"#);
    assert!(!too_large_for_all(&round("1e6")));
    assert!(!too_large_for_all(&round("0.00000000000001e3")));
    assert!(too_large_for_all(&round("1e13")));
    assert!(too_large_for_all(&round("10000000000000.5")));
    let names =
        r##"<g id="9e99" class="n99999999999999" fill="#1e9999"><path d="M0-1e2.5.5"/></g>"##;
    assert!(!too_large_for_all(names));
}

#[test]
fn only_a_line_of_ordinary_length_is_dashed() {
    let dashed = |width: u32| {
        let content =
            format!(r#"<path id="p" d="M0 0L{width} 1" stroke="red" stroke-dasharray="9 9"/>"#);
        let tree = within(&content, Most::default()).0.unwrap();
        let Some(Node::Path(path)) = tree.node_by_id("p") else {
            panic!("no line");
        };
        path.stroke().unwrap().dasharray().is_some()
    };
    assert!(dashed(9_000_000));
    assert!(!dashed(11_000_000));
}

#[test]
fn layers_alive_together_are_counted() {
    let content = format!(
        "{}<rect width='100' height='100' fill='red'/>{}",
        "<g opacity='.5'>".repeat(5),
        "</g>".repeat(5)
    );
    let tree = within(&content, Most::default()).0.unwrap();
    let drawn = |pictures: u64, live: &dyn Fn() -> bool| {
        let mut pixmap = tiny_skia::Pixmap::new(100, 100).unwrap();
        let whole = 4 * 104 * 104;
        let place = tiny_skia::Transform::identity();
        draw(&tree, place, &mut pixmap, pictures * whole, live)
    };
    assert_eq!(drawn(5, &|| true), Ok(()));
    assert_eq!(drawn(3, &|| true), Err(too_large()));
    assert!(matches!(drawn(5, &|| false), Err(DecodeError::Invalid(_))));
}

const SHADOWED: &str = r##"<filter id="f" x="0" y="0" width="100" height="100" filterUnits="userSpaceOnUse">
    <feFlood flood-opacity="0" result="none"/><feBlend in="SourceGraphic" in2="none" result="shape"/>
    <feColorMatrix in="SourceAlpha" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0" result="hard"/>
    <feOffset dx="3" dy="4"/><feGaussianBlur stdDeviation="2"/>
    <feComposite in2="hard" operator="arithmetic" k2="-1" k3="1"/>
    <feColorMatrix values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 .5 0"/><feBlend in2="shape"/></filter>
    <g filter="url(#f)"><rect x="10" y="10" width="80" height="80" rx="9" fill="#39f"/></g>"##;

const CLOUDS: &str = r##"<filter id="f" x="0" y="0" width="1" height="1"><feTurbulence baseFrequency=".04" numOctaves="3"/></filter>
    <rect width="100" height="100" filter="url(#f)"/>"##;

/// The layer of a small tile ends where the filter's area goes on.
#[test]
fn a_filter_looks_the_same_in_a_tile() {
    for content in [SHADOWED, CLOUDS] {
        let svg = Svg::parse(drawing(content).as_bytes()).unwrap();
        let full = svg.render(16.).unwrap();
        for (x, y) in [(100, 100), (700, 700), (1300, 900)] {
            let tile = svg.render_region(16., x, y, 160, 120).unwrap();
            for row in 0..120 {
                let start = ((y as usize + row) * full.width as usize + x as usize) * 4;
                let expected = &full.pixels[start..start + 640];
                let drawn = &tile.pixels[row * 640..][..640];
                assert!(expected == drawn, "tile {x}, {y}, row {row}");
            }
        }
    }
}

#[test]
fn a_spot_light_shines_on_its_place_after_another_filter() {
    let lit = |filters: &str| {
        let content = format!(
            r##"<filter id="a" x="0" y="0" width="100" height="100" filterUnits="userSpaceOnUse"><feOffset/></filter>
            <filter id="b" x="10" y="50" width="80" height="40" filterUnits="userSpaceOnUse">
            <feDiffuseLighting><feSpotLight x="50" y="60" z="20" pointsAtX="50" pointsAtY="70" limitingConeAngle="20"/></feDiffuseLighting></filter>
            <rect width="100" height="100" filter="{filters}"/>"##
        );
        let svg = Svg::parse(drawing(&content).as_bytes()).unwrap();
        svg.render(1.).unwrap().pixels
    };
    let alone = lit("url(#b)");
    let bright = |y: usize| alone[(y * 100 + 50) * 4];
    assert!(bright(68) > 100 && bright(88) == 0);
    assert!(alone == lit("url(#a) url(#b)"));
}

#[test]
fn a_displacement_moves_dots_as_far_as_it_says() {
    let content = r##"<filter id="f" x="0" y="0" width="100" height="100" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB">
        <feFlood flood-color="#ff8080" result="map"/>
        <feDisplacementMap in="SourceGraphic" in2="map" scale="20" xChannelSelector="R" yChannelSelector="G"/></filter>
        <g filter="url(#f)"><rect x="40" y="40" width="20" height="20" fill="red"/></g>"##;
    let svg = Svg::parse(drawing(content).as_bytes()).unwrap();
    let frame = svg.render(1.).unwrap();
    let red = |x: usize| frame.pixels[(50 * 100 + x) * 4 + 3] == 255;
    assert_eq!(
        (red(29), red(31), red(49), red(51)),
        (false, true, true, false)
    );
}

fn percent(data: &[u8]) -> String {
    data.iter().map(|byte| format!("%{byte:02X}")).collect()
}

fn holding(kind: &str, data: &[u8]) -> crate::decode::Frame {
    let content = format!(
        r#"<image width="100" height="100" href="data:{kind},{}"/>"#,
        percent(data)
    );
    let svg = Svg::parse(drawing(&content).as_bytes()).unwrap();
    svg.render(1.).unwrap()
}

#[test]
fn a_drawing_inside_a_drawing_is_read_as_carefully() {
    let red = |frame: &crate::decode::Frame| frame.pixels[..4] == [255, 0, 0, 255];
    let square = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="red"/></svg>"#;
    let standard = r#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">"#;
    let two = r#"<!DOCTYPE svg [<!ENTITY a "x"><!ENTITY b "&a;">]>"#;
    for kind in ["image/svg+xml", "text/plain"] {
        assert!(red(&holding(kind, square.as_bytes())), "{kind}");
        let named = format!("{standard}{square}");
        assert!(red(&holding(kind, named.as_bytes())), "{kind}");
        let hiding = format!("{two}{}", square.replace("<rect", "<text>&b;</text><rect"));
        let frame = holding(kind, hiding.as_bytes());
        assert!(frame.pixels.iter().all(|byte| *byte == 0), "{kind}");
    }
}

#[test]
fn a_picture_inside_a_drawing_is_checked_like_a_photo() {
    use image::ImageFormat::{Gif, Jpeg, Png, WebP};
    let encoded = |format| {
        let square = image::RgbImage::from_pixel(4, 4, image::Rgb([255, 0, 0]));
        let mut out = std::io::Cursor::new(Vec::new());
        square.write_to(&mut out, format).unwrap();
        out.into_inner()
    };
    for (kind, format) in [("png", Png), ("jpeg", Jpeg), ("gif", Gif), ("webp", WebP)] {
        let data = encoded(format);
        for kind in [format!("image/{kind}"), "text/plain".into()] {
            assert!(holding(&kind, &data).pixels[0] > 250, "{kind}");
        }
    }
    let mut stated = encoded(Png);
    stated[16..24].copy_from_slice(&[0, 0, 0x4e, 0x20, 0, 0, 0x4e, 0x20]);
    let frame = holding("image/png", &stated);
    assert!(frame.pixels.iter().all(|byte| *byte == 0));
}

/// A black PNG, one bit for each dot. Of a giant one only the start is there.
fn black(width: u32, height: u32) -> Vec<u8> {
    use std::io::Write;
    let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let row = vec![0; 1 + width.div_ceil(8) as usize];
    for _ in 0..height.min(10_000) {
        packed.write_all(&row).unwrap();
    }
    let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
    head.extend([1, 0, 0, 0, 0]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [
        (b"IHDR", head),
        (b"IDAT", packed.finish().unwrap()),
        (b"IEND", vec![]),
    ] {
        png.extend((data.len() as u32).to_be_bytes());
        let mut sum = flate2::Crc::new();
        for part in [&kind[..], &data] {
            sum.update(part);
            png.extend(part);
        }
        png.extend(sum.sum().to_be_bytes());
    }
    png
}

#[test]
fn a_photo_too_large_by_itself_is_drawn_in_a_drawing_or_refused_aloud() {
    let shown = holding("image/png", &black(14_000, 10_000));
    assert_eq!(shown.pixels[(50 * 100 + 50) * 4 + 3], 255);
    let giant = percent(&black(60_000, 60_000));
    let content = format!(r#"<image width="9" height="9" href="data:image/png,{giant}"/>"#);
    let svg = Svg::parse(drawing(&content).as_bytes()).unwrap();
    assert_eq!(svg.render(1.).err(), Some(too_large()));
}

#[test]
fn a_plot_with_very_many_marks_opens() {
    let marks = |count| repeated(count, |n| format!(r##"<use href="#m" x="{}"/>"##, n % 100));
    let plot = |count| {
        format!(
            r#"<defs><path id="m" d="M0 0h1v1z"/></defs>{}"#,
            marks(count)
        )
    };
    assert!(!too_large_for_all(&plot(400_000)));
}

#[test]
fn a_very_thin_drawing_stays_a_small_picture() {
    for (w, h) in [("0.01", "4000000000"), ("4000000000", "0.01")] {
        let xml = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"/>"#);
        let svg = Svg::parse(xml.as_bytes()).unwrap();
        let (w, h) = svg.size();
        let scale = svg.effective_scale(1.);
        let side = |length: f32| f64::from((length * scale).ceil().max(1.));
        assert!(side(w) * side(h) <= 2. * 64. * 1024. * 1024.);
    }
}

#[test]
fn a_photo_fill_keeps_its_pattern() {
    let content = r##"<pattern id="p" width="1" height="1"><rect width="50" height="50" fill="red"/></pattern><rect id="r" width="50" height="50" fill="url(#p)"/>"##;
    let tree = within(content, Most::default()).0.unwrap();
    let Some(Node::Path(path)) = tree.node_by_id("r") else {
        panic!("no shape");
    };
    assert!(matches!(path.fill().unwrap().paint(), Paint::Pattern(_)));
    let svg = Svg::parse(drawing(content).as_bytes()).unwrap();
    let frame = svg.render_region(2000., 40_000, 40_000, 64, 64).unwrap();
    assert!(
        frame
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [255, 0, 0, 255])
    );
}

/// The letters of a line and where each stands, from left to right.
fn letters(attributes: &str, text: &str) -> Vec<(String, f32)> {
    let xml = drawing(&format!(
        r#"<text id="t" y="50" font-size="10" {attributes}>{text}</text>"#
    ));
    let options = Options {
        fontdb: crate::svg::fonts(),
        ..Options::default()
    };
    let tree = read(&document(&xml).unwrap(), &options).unwrap();
    let Some(Node::Text(text)) = tree.node_by_id("t") else {
        panic!("no text");
    };
    let mut letters: Vec<_> = text
        .layouted()
        .iter()
        .flat_map(|span| &span.positioned_glyphs)
        .map(|glyph| (glyph.text.clone(), glyph.transform().tx))
        .collect();
    letters.sort_by(|a, b| a.1.total_cmp(&b.1));
    letters
}

fn words(letters: &[(String, f32)]) -> String {
    letters.iter().map(|(letter, _)| letter.as_str()).collect()
}

#[test]
fn an_emoji_leaves_the_letters_of_its_line_in_their_own_font() {
    for font in ["Helvetica", "Arial", "Times New Roman"] {
        let family = format!(r#"font-family="{font}""#);
        let steps = |text: &str| -> Vec<f32> {
            let line = letters(&family, text);
            let word = &line[line.len() - 4..];
            word.windows(2).map(|pair| pair[1].1 - pair[0].1).collect()
        };
        for (line, word) in [("✅ Done", "Done"), ("📊 Data", "Data")] {
            for (with, alone) in steps(line).iter().zip(steps(word)) {
                assert!((with - alone).abs() < 0.01, "{font} {line}");
            }
        }
    }
    let content = r#"<text x="10" y="50" font-size="40">✅</text>"#;
    let svg = Svg::parse(drawing(content).as_bytes()).unwrap();
    let frame = svg.render(1.).unwrap();
    let mut dots = frame.pixels.as_chunks::<4>().0.iter();
    assert!(dots.any(|[r, g, _, a]| *a > 0 && g.saturating_sub(*r) > 40));
}

#[test]
fn hebrew_without_kerning_keeps_its_order() {
    for font in ["Arial", "Times New Roman", "Arial Hebrew"] {
        let family = format!(r#"font-family="{font}""#);
        let kerned = letters(&family, "שלום");
        assert_eq!(words(&kerned), "םולש", "{font}");
        let plain = letters(&format!(r#"{family} font-kerning="none""#), "שלום");
        assert_eq!(words(&plain), "םולש", "{font}");
    }
}

#[test]
fn a_very_long_joined_line_keeps_all_its_letters_in_order() {
    let digits = |count: usize| repeated(count, |n| (n % 10).to_string());
    let line = letters(r#"font-family="Arial""#, &digits(4500));
    assert_eq!(words(&line), digits(4500));

    let family = r#"font-family="Arial""#;
    let word = "\u{628}".repeat(4500);
    let joined = letters(family, &format!("{word} \u{62A}"));
    assert_eq!(joined.len(), 4502);
    assert_eq!(joined[0].0, "\u{62A}");
}

#[test]
fn text_after_a_paragraph_mark_is_drawn() {
    let line = words(&letters(r#"font-family="Arial""#, "ab\u{2029}cd"));
    let (ab, cd) = (line.find("ab").unwrap(), line.find("cd").unwrap());
    assert!(ab < cd);
}
