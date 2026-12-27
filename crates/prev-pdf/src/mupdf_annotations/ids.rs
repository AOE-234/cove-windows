//! The id prev uses for a mark: `/NM` when present, otherwise its object
//! number. A mark written inside the list of its page has no number, and goes by
//! its place there. Before a mark on that page changes, [`number_marks`] gives
//! each such one an object of its own, named by the id it had, so that it is
//! still found, and can be put back, once the list has changed. Only looking at
//! a page changes nothing.

use super::*;
use crate::mupdf_pages::{check_page, name};

pub(super) fn annotation_id(page: &PdfObject, place: usize, object: &PdfObject) -> String {
    let number = |object: &PdfObject| object.as_indirect().unwrap_or(0);
    string_entry(object, "NM").unwrap_or_else(|| match number(object) {
        0 => format!("inside-{}-{place}", number(page)),
        number => format!("object-{number}"),
    })
}

pub(crate) fn number_marks(document: &mut PdfDocument, page: usize) -> Result<()> {
    let page = document.find_page(check_page(document, page)?)?;
    let Some(mut list) = page.get_dict("Annots")? else {
        return Ok(());
    };
    let mut place = 0;
    for index in 0..list.len()? as i32 {
        let Some(mut entry) = list.get_array(index)? else {
            continue;
        };
        let kind = name(&entry, "Subtype").unwrap_or_default();
        if !entry.is_dict()? || matches!(&kind[..], b"Link" | b"Popup" | b"Widget") {
            continue;
        }
        if !entry.is_indirect()? {
            let id = annotation_id(&page, place, &entry);
            entry.dict_put("NM", PdfObject::new_string(&id)?)?;
            list.array_put(index, document.add_object(&entry)?)?;
        }
        place += 1;
    }
    Ok(())
}

pub(crate) fn find(page: &PdfPage, id: &str) -> Result<PdfAnnotation> {
    page.annotations()
        .enumerate()
        .find(|(place, annot)| annotation_id(&page.object(), *place, &annot.object()) == id)
        .map(|(_, annot)| annot)
        .ok_or_else(|| Error::Engine(format!("no annotation {id}")))
}
