use crate::beside_redactions::rewritten;
use crate::harness::{edit_doc, open_handle, qpdf_whole_file};
use crate::redaction_leftovers::{PAGE, document, form, one_page, picture, stream};
use crate::text_beside_redactions::{all_else_stays, looks_the_same_beside};
use futures::executor::block_on;
use prev_pdf::annotation::{Annotation, Kind, new_id};
use prev_pdf::geometry::Rect;
use prev_pdf::worker::{Edit, PageEdit, flatten};

pub(crate) const FEW: &str = "<< /Type /Font /Subtype /Type0 /BaseFont /KozMinPro-Regular \
/Encoding /UniJIS-UCS2-H /DescendantFonts [<< /Type /Font /Subtype /CIDFontType0 \
/BaseFont /KozMinPro-Regular /DW 1000 \
/FontDescriptor << /Type /FontDescriptor /FontName /KozMinPro-Regular /Flags 6 \
/FontBBox [-195 -272 1110 1075] /Ascent 880 /Descent -120 /ItalicAngle 0 /StemV 86 >> \
/CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 4 >> >>] >>";

pub(crate) const WORD: &str = "BT /F1 12 Tf 30 200 Td (SECRETword) Tj ET";
pub(crate) const MASK: &str = "/Group << /S /Transparency /CS /DeviceGray >> \
/Resources << /Font << /F1 @font@ >> >>";
pub(crate) const SOFT: &str = "<< /SMask << /S /Luminosity /G @mask@ >> >>";

/// A pattern that repeats `content` after `step` points.
pub(crate) fn cell(step: u32, content: &str) -> String {
    let entries = format!(
        "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 {step} {step}] /XStep {step} \
/YStep {step} /Resources << /Font << /F1 @font@ >> >>"
    );
    stream(&entries, content)
}

fn unpacked(bytes: &[u8]) -> String {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    qpdf_whole_file(file.path()).to_lowercase()
}

#[test]
fn codes_that_a_font_has_no_letter_for_go_with_the_words_around_them() {
    let fonts = format!("/Font << /F1 @font@ /Few {FEW} >>");
    let word = Rect::new(18., 80., 120., 105.);
    for shown in [
        "<062806290661> Tj",
        "<4e000628066106290661> Tj",
        "[<0628> -300 <0629> 20 <0661>] TJ",
    ] {
        let content = format!(
            "BT /Few 18 Tf 20 200 Td {shown} 0 -60 Td <062b4e8c062c> Tj \
/F1 12 Tf 0 -60 Td (kept) Tj ET"
        );
        let page = one_page(&fonts, &content);
        let saved = unpacked(&rewritten(&page, &[word]));
        for gone in ["0628", "0629", "0661", "4e00"] {
            assert!(!saved.contains(gone), "{gone} of {shown}");
        }
        assert!(saved.contains("062b4e8c062c") && saved.contains("(kept)"));
        all_else_stays(&page, None);
    }
}

#[test]
fn a_letter_with_a_width_below_nothing_goes() {
    let content = "BT /F1 18 Tf 20 200 Td (left) Tj 100 0 Td (right) Tj \
/Back 18 Tf -40 0 Td (-) Tj 0 -60 Td (-) Tj ET";
    let page = format!(
        "<< {PAGE} /Contents @content@ /Resources << /Font << /F1 @font@ /Back @back@ >> >> >>"
    );
    let back = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
/FirstChar 45 /LastChar 45 /Widths [-.2] /CharProcs << /hyphen @line@ >> \
/Encoding << /Type /Encoding /Differences [45 /hyphen] >> >>";
    let parts = [
        ("page", page),
        ("content", stream("", content)),
        ("back", back.into()),
        ("line", stream("", "-.2 0 -.2 .3 0 .4 d1 -.2 .3 .2 .1 re f")),
    ];
    let page = document("", "/Kids [@page@] /Count 1", &parts);
    let saved = unpacked(&rewritten(&page, &[Rect::new(70., 80., 90., 105.)]));
    assert_eq!(saved.matches("(-)").count(), 1);
    assert!(saved.contains("(left)") && saved.contains("(right)"));
    all_else_stays(&page, None);
}

#[test]
fn a_pattern_and_a_font_that_only_showed_marked_words_go() {
    let list = "/Font << /F1 @font@ /Drawn @drawn@ >> /Pattern << /Cell @cell@ >>";
    let page = format!("<< {PAGE} /Contents @content@ /Resources << {list} >> >>");
    let shown = format!(
        "{WORD} q /Pattern cs /Cell scn 20 190 90 30 re f Q \
BT /Drawn 1 Tf 20 200 Td (a) Tj /F1 12 Tf 0 -90 Td (kept) Tj ET"
    );
    let drawn = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 80 20] /FontMatrix [1 0 0 1 0 0] \
/FirstChar 97 /LastChar 97 /Widths [80] /CharProcs << /a @a@ >> \
/Encoding << /Type /Encoding /Differences [97 /a] >> >>";
    let parts = [
        ("page", page),
        ("content", stream("", &shown)),
        ("cell", cell(300, WORD)),
        ("drawn", drawn.into()),
        ("a", stream("", &format!("80 0 0 0 80 20 d1 {WORD}"))),
    ];
    let page = document("", "/Kids [@page@] /Count 1", &parts);
    let saved = unpacked(&rewritten(&page, &[Rect::new(10., 70., 120., 115.)]));
    assert!(saved.contains("(kept)") && !saved.contains("secret"));
}

fn accepted(bytes: &[u8], areas: &[Rect]) -> bool {
    let dir = tempfile::tempdir().unwrap();
    let (handle, _, _) = open_handle(&dir, "words.pdf", bytes);
    for area in areas {
        let mark = Annotation::new(new_id(), Kind::Redact, *area);
        edit_doc(&handle, 0, Edit::Add(mark, None));
    }
    flatten(block_on(handle.pages(PageEdit::ApplyRedactions))).is_ok()
}

/// A page filled with `shown` in a pattern of `cell`, and with a word beside it.
fn patterned(cell: String, shown: &str) -> Vec<u8> {
    let list = "/Font << /F1 @font@ >> /Pattern << /Cell @cell@ >>";
    let page = format!("<< {PAGE} /Contents @content@ /Resources << {list} >> >>");
    let shown = format!(
        "BT /F1 12 Tf 200 20 Td (page) Tj ET q /Pattern cs /Cell scn {shown} Q \
BT /F1 12 Tf 200 40 Td (next) Tj ET"
    );
    let parts = [
        ("page", page),
        ("content", stream("", &shown)),
        ("cell", cell),
    ];
    document("", "/Kids [@page@] /Count 1", &parts)
}

const DRAFT: &str = "1 0 0 rg BT /F1 9 Tf 10 30 Td (DRAFT) Tj ET 0 0 1 rg 60 5 9 9 re f";

#[test]
fn words_that_a_pattern_also_shows_beside_a_mark_may_stay() {
    let corner = Rect::new(0., 0., 82., 80.);
    let page = patterned(cell(75, DRAFT), "0 0 300 300 re f");
    let saved = rewritten(&page, &[corner]);
    assert!(unpacked(&saved).contains("(draft)"));
    looks_the_same_beside(&page, &saved, corner);
}

#[test]
fn words_that_a_pattern_shows_only_under_a_mark_go() {
    let corner = Rect::new(0., 0., 82., 80.);
    let edge = Rect::new(0., 0., 82., 300.);
    // Its lowest 145 rows of cells show only what is empty.
    let tall = cell(75, DRAFT)
        .replace("[0 0 75 75]", "[0 0 75 300]")
        .replace("/YStep 75", "/YStep 2");
    let two = format!("1 0 0 rg {WORD} BT /F1 12 Tf 30 100 Td (kept) Tj ET");
    let word = Rect::new(20., 85., 120., 110.);
    let gs = "0 0 400 400 re W n 1 w 1 J";
    for (cell, shown, mark, gone) in [
        (cell(75, DRAFT), "0 220 84 80 re f", corner, "draft"),
        (cell(75, DRAFT), "0 220 84 80 re S", corner, "draft"),
        (tall, "0 0 84 300 re f", edge, "draft"),
        (cell(300, &two), "10 10 280 280 re f", word, "secretword"),
        (
            cell(300, &two),
            "10 10 280 280 re f /Cell scn 5 5 9 9 re f",
            word,
            "secretword",
        ),
        (
            cell(300, &two),
            &format!("{gs} 10 10 280 280 re B 0 0 5 5 re W n"),
            word,
            "secretword",
        ),
    ] {
        let page = patterned(cell, shown);
        let bytes = rewritten(&page, &[mark]);
        let saved = unpacked(&bytes);
        assert!(!saved.contains(gone), "{shown}");
        assert!(saved.contains("(page)") && saved.contains("(next)"));
        assert_eq!(saved.contains("(kept)"), gone != "draft");
        looks_the_same_beside(&page, &bytes, mark);
    }
}

#[test]
fn words_in_the_drawing_of_a_marked_letter_do_not_stay_unsaid() {
    let page = |word: &str, shown: &str| {
        let list = "/Font << /F1 @font@ /Drawn @drawn@ >>";
        let page = format!("<< {PAGE} /Contents @content@ /Resources << {list} >> >>");
        let drawn = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 80 20] /FirstChar 97 \
/FontMatrix [.01 0 0 .01 0 0] /LastChar 98 /Widths [80 80] /CharProcs << /a @a@ /b @b@ >> \
/Resources << /Font << /F1 @font@ >> >> \
/Encoding << /Type /Encoding /Differences [97 /a /b] >> >>";
        let word = format!("80 0 0 0 80 20 d1 BT /F1 12 Tf 0 4 Td {word} Tj ET");
        let shown = format!("BT /Drawn 100 Tf 20 200 Td {shown} ET");
        let parts = [
            ("page", page),
            ("content", stream("", &shown)),
            ("drawn", drawn.into()),
            ("a", stream("", &word)),
            ("b", stream("", "80 0 0 0 80 20 d1 0 0 40 9 re f")),
        ];
        document("", "/Kids [@page@] /Count 1", &parts)
    };
    let mark = [Rect::new(10., 70., 110., 110.)];
    let both = "(a) Tj 0 -90 Td (b) Tj";
    for word in ["(SECRETword)", "<5345>", "(S\\105)"] {
        assert!(accepted(&page(word, "(a) Tj"), &mark));
        assert!(accepted(&page(word, "(a) Tj 0 -90 Td (a) Tj"), &mark));
        assert!(accepted(&page(word, "(b) Tj 0 -90 Td (a) Tj"), &mark));
        assert!(!accepted(&page(word, both), &mark), "{word}");
    }
    let dots = "BI /W 8 /H 3 /BPC 8 /CS /G ID xx (Tj) SECRET Tj ' (xyz EI (S)";
    for letter in ["(S)", "<53>", "(\\123)", dots] {
        assert!(accepted(&page(letter, both), &mark), "{letter}");
    }
}

#[test]
fn marked_words_in_a_soft_mask_go_and_the_others_stay() {
    let words = format!("1 g {WORD} BT /F1 12 Tf 30 100 Td (kept) Tj ET");
    let list = format!("/Font << /F1 @font@ >> /ExtGState << /Soft {SOFT} >>");
    let shown = "BT /F1 12 Tf 200 20 Td (page) Tj ET q /Soft gs 1 0 0 rg 10 10 280 280 re f Q";
    let one = |place: &str| format!("<< {PAGE} /Contents {place} /Resources @list@ >>");
    for (other, kids) in [("", 1), ("@two@", 2)] {
        let parts = [
            ("one", one("@content@")),
            ("two", one("@plain@")),
            ("list", format!("<< {list} >>")),
            ("content", stream("", shown)),
            ("plain", stream("", "0 0 9 9 re f")),
            ("mask", form(MASK, &words)),
        ];
        let page = document("", &format!("/Kids [@one@ {other}] /Count {kids}"), &parts);
        let mark = Rect::new(20., 85., 120., 110.);
        let bytes = rewritten(&page, &[mark]);
        let saved = unpacked(&bytes);
        assert!(!saved.contains("secret"), "{kids} pages");
        assert!(saved.contains("(kept)") && saved.contains("(page)"));
        looks_the_same_beside(&page, &bytes, mark);
        let nothing_marked = unpacked(&rewritten(&page, &[Rect::new(2., 2., 8., 8.)]));
        assert!(nothing_marked.contains("(secretword)"));
    }
}

#[test]
fn a_picture_in_a_pattern_or_a_soft_mask_goes_where_it_is_marked() {
    let gray = "/Group << /S /Transparency /CS /DeviceGray >>";
    let tile = "/PatternType 1 /PaintType 1 /TilingType 1 /XStep 300 /YStep 300";
    let list = "/Resources << /XObject << /Im @im@ >> >>";
    let shown = "q 200 0 0 200 50 50 cm /Im Do Q";
    let page = format!(
        "<< {PAGE} /Contents @content@ /Resources << /Font << /F1 @font@ >> \
/ExtGState << /Soft {SOFT} >> /Pattern << /Cell @cell@ >> >> >>"
    );
    for used in ["/Soft gs 0 0 1 rg", "/Pattern cs /Cell scn"] {
        let parts = [
            ("page", page.clone()),
            (
                "content",
                stream("", &format!("q {used} 9 9 280 280 re f Q")),
            ),
            ("mask", form(&format!("{gray} {list}"), shown)),
            (
                "cell",
                stream(&format!("{tile} /BBox [0 0 300 300] {list}"), shown),
            ),
            ("im", picture("0123456789")),
        ];
        let page = document("", "/Kids [@page@] /Count 1", &parts);
        let mark = Rect::new(40., 40., 150., 260.);
        let saved = rewritten(&page, &[mark]);
        let text = unpacked(&saved);
        assert!(
            !text.contains("01234") && !text.contains("3031323334"),
            "{used}"
        );
        looks_the_same_beside(&page, &saved, mark);
    }
}

#[test]
fn a_background_of_many_small_pictures_is_no_reason_to_refuse() {
    let tile = |size: f32| {
        let entries = format!(
            "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 {size} {size}] /XStep {size} \
/YStep {size} /Resources << /XObject << /Im @im@ >> >>"
        );
        stream(&entries, &format!("q {size} 0 0 {size} 0 0 cm /Im Do Q"))
    };
    let page = format!(
        "<< {PAGE} /Contents @content@ /Resources << /Font << /F1 @font@ >> \
/Pattern << /Cell @cell@ >> >> >>"
    );
    let word = Rect::new(20., 85., 120., 110.);
    let everything = Rect::new(0., 0., 300., 300.);
    let all = "-9 -9 330 330";
    for (size, shape, mark, stays) in [
        (2., all, word, true),
        (20., all, word, true),
        (0.96, "200 100 60 60", word, true),
        (0.96, "100 180 60 60", word, true),
        (20., "9 100 260 .4", word, true),
        (2., all, everything, false),
        (20., all, everything, false),
        (0.96, "100 180 60 60", everything, false),
        (20., "9 100 260 .4", everything, false),
    ] {
        let shown = format!("q /Pattern cs /Cell scn {shape} re f Q {WORD}");
        let parts = [
            ("page", page.clone()),
            ("content", stream("", &shown)),
            ("cell", tile(size)),
            ("im", picture("vwxyz{|}")),
        ];
        let page = document("", "/Kids [@page@] /Count 1", &parts);
        let bytes = rewritten(&page, &[mark]);
        let saved = unpacked(&bytes);
        assert!(!saved.contains("secret"));
        assert_eq!(saved.contains("vwxyz{|}"), stays, "{size} in {shape}");
        looks_the_same_beside(&page, &bytes, mark);
    }
}

#[test]
fn words_that_a_pattern_shows_beyond_the_page_go_with_the_page() {
    let page = patterned(cell(75, DRAFT), "-150 -150 600 600 re f");
    let saved = rewritten(&page, &[Rect::new(0., 0., 300., 300.)]);
    assert!(!unpacked(&saved).contains("draft"));
}
