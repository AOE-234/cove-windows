//! Cropping and redacting pages.
//!
//! A redacted page also loses the copies other programs keep of it as it was:
//! its thumbnail, `PieceInfo` and `Metadata`. MuPDF draws a mark's overlay
//! (`RO`) in place of the black box, but without its fonts or position, so
//! another app's could leave nothing there; only Cove's own colored box stays.
//! Property lists get numbers of their own first, so that one no page uses any
//! more can be found and taken out of a list that pages share.

use super::*;
use crate::engine::WriteStop;
use crate::mupdf_annotations::number_array;
use mupdf::pdf::PdfPage;

mod covered;
mod drawn;
use drawn::Drawn;

fn number(object: &PdfObject) -> i32 {
    object.as_indirect().unwrap_or(0)
}

fn dict(object: &PdfObject, key: &str) -> Result<Option<PdfObject>> {
    Ok(match object.get_dict(key)? {
        Some(value) if value.is_dict()? => Some(value),
        _ => None,
    })
}

fn rect_entry(object: &PdfObject, key: &str) -> Result<Option<[f32; 4]>> {
    let Some(array) = object.get_dict(key)? else {
        return Ok(None);
    };
    if !array.is_array()? || array.len()? != 4 {
        return Ok(None);
    }
    let mut values = [0.0; 4];
    for (index, value) in values.iter_mut().enumerate() {
        *value = array
            .get_array(index as i32)?
            .map_or(Ok(0.0), |number| number.as_float())?;
    }
    Ok(Some(values))
}

pub(crate) fn crop_page(document: &PdfDocument, page: usize, rect: Rect) -> Result<CropBox> {
    let index = check_page(document, page)?;
    let pdf_page = document.load_pdf_page(index)?;
    let space = Space::of(&pdf_page)?;
    let inverse = pdf_page
        .ctm()?
        .invert()
        .ok_or_else(|| Error::Engine("page transform cannot be inverted".into()))?;
    let user = mupdf::Rect::new(
        rect.x0 + space.x0,
        rect.y0 + space.y0,
        rect.x1 + space.x0,
        rect.y1 + space.y0,
    )
    .transform(&inverse);
    let mut object = pdf_page.object();
    let before = CropBox(rect_entry(&object, "CropBox")?);
    let media = object
        .get_dict_inheritable("MediaBox")
        .ok()
        .flatten()
        .and_then(|media| {
            let value = |index| media.get_array(index).ok()??.as_float().ok();
            Some([value(0)?, value(1)?, value(2)?, value(3)?])
        })
        .map(|[a, b, c, d]| [a.min(c), b.min(d), a.max(c), b.max(d)]);
    let mut crop = [user.x0, user.y0, user.x1, user.y1];
    if let Some(media) = media {
        crop = [
            crop[0].max(media[0]),
            crop[1].max(media[1]),
            crop[2].min(media[2]),
            crop[3].min(media[3]),
        ];
    }
    if crop[2] - crop[0] < 1.0 || crop[3] - crop[1] < 1.0 {
        return Err(Error::CropOutsidePage);
    }
    object.dict_put("CropBox", number_array(document, &crop)?)?;
    Ok(before)
}

pub(crate) fn set_crop_box(document: &PdfDocument, page: usize, crop: &CropBox) -> Result<CropBox> {
    let index = check_page(document, page)?;
    let mut object = document.find_page(index)?;
    let before = CropBox(rect_entry(&object, "CropBox")?);
    match crop.0 {
        Some(rect) => object.dict_put("CropBox", number_array(document, &rect)?)?,
        None => object.dict_delete("CropBox")?,
    }
    Ok(before)
}

/// Letters touching a mark, the part of a picture under it and drawings
/// wholly under it are removed, and the marks become black boxes. A drawing
/// only partly under a mark is covered but stays in the file whole.
const REDACT: PdfRedactOptions = PdfRedactOptions {
    black_boxes: true,
    image_method: PdfRedactImageMethod::Pixels,
    line_art: PdfRedactLineArtMethod::RemoveIfCovered,
    text: PdfRedactTextMethod::Remove,
};

pub(crate) fn apply_redactions(document: &mut PdfDocument, rewrite: &mut bool) -> Result<usize> {
    let mut marked = Vec::new();
    let mut applied = 0;
    // Read every page first: one that fails then leaves the document whole.
    for index in 0..page_count(document)? {
        let page = document.load_pdf_page(index as i32)?;
        let marks = page
            .annotations()
            .filter(|annot| annot.r#type().ok() == Some(PdfAnnotationType::Redact))
            .count();
        if marks > 0 {
            let found = covered::find(&page)?;
            marked.push((page, found));
            applied += marks;
        }
    }
    if applied > 0 {
        *rewrite = true;
        redact_pages(document, marked)
            .map_err(|_| Error::WritesStopped(WriteStop::HalfRedacted))?;
    }
    Ok(applied)
}

const PRIVATE_COPIES: [&str; 3] = ["Thumb", "PieceInfo", "Metadata"];

fn redact_pages(document: &mut PdfDocument, marked: Vec<(PdfPage, covered::Found)>) -> Result<()> {
    let mut covered = covered::Covered::default();
    let mut replaced = HashSet::new();
    for (mut page, found) in marked {
        for mark in page.annotations() {
            drop_foreign_overlay(mark.object())?;
        }
        let mut object = page.object();
        number_tag_properties(document, &object)?;
        let before = Drawn::on(&object)?;
        page.redact_with_options(REDACT)?;
        let after = Drawn::on(&object)?;
        replaced.extend(before.difference(&after));
        for key in PRIVATE_COPIES {
            object.dict_delete(key)?;
        }
        covered.take_off(document, &page, found)?;
    }
    document.catalog()?.dict_delete("PieceInfo")?;
    if !replaced.is_empty() {
        let kept = Drawn::anywhere(document)?;
        replaced.retain(|number| !kept.contains(number));
        let_go(document, &replaced)?;
    }
    covered.forget(document)
}

fn drop_foreign_overlay(mut mark: PdfObject) -> Result<()> {
    if name(&mark, "Subtype").as_deref() == Some(b"Redact")
        && mark.get_dict("RO")?.is_some()
        && !dict(&mark, "RO")?.is_some_and(|form| matches!(form.get_dict("CoveFill"), Ok(Some(_))))
    {
        mark.dict_delete("RO")?;
    }
    Ok(())
}

fn number_tag_properties(document: &mut PdfDocument, page: &PdfObject) -> Result<()> {
    let list = page.get_dict_inheritable("Resources")?;
    let Some(mut properties) = list
        .map(|list| dict(&list, "Properties"))
        .transpose()?
        .flatten()
    else {
        return Ok(());
    };
    for (key, value) in dict_entries(&properties)? {
        if let Some(value) = value.filter(|value| number(value) == 0) {
            properties.dict_put(key, document.add_object(&value)?)?;
        }
    }
    Ok(())
}
