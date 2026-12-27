//! What lies on a page under its redactions: marks, comments, links and form
//! fields. One that a redaction only partly covers goes too. So do the other
//! places that repeat its words: its pop-up and replies, the value its field
//! shares with other boxes, the tags for screen readers and a form's XFA copy.
//!
//! A covered box takes the value it shows with it, so other boxes of the same
//! field turn blank. A round or tick box shows one if it is on, or if the
//! field's value is its own: some apps write the value and not `AS`, and the
//! value as text, which can take two bytes a letter.
//!
//! A highlight over several lines counts line by line, unless its lines are
//! not where its `Rect` is. A note's icon stays upright and the same size when
//! its page is turned, so where it is drawn counts as well as its `Rect`.
//!
//! A broken file can refer to an object it lacks, or lead round in a circle.
//! That counts as nothing being there: an error here would come after some
//! pages have changed. A signature that certifies the document is listed in
//! the catalog's `Perms` too, and goes from there.

use super::*;
use crate::mupdf_annotations::value_owner;
use mupdf::pdf::{AnnotationFlags, PdfAnnotation, PdfPage, WidgetType};

type Area = [f32; 4];

/// A page's annotations, before it is redacted.
pub(super) struct Found {
    covered: Vec<PdfObject>,
    kept: Vec<PdfObject>,
    gone: HashSet<i32>,
}

#[derive(Default)]
pub(super) struct Covered {
    gone: HashSet<i32>,
    emptied: HashSet<i32>,
    values: HashSet<i32>,
    fields: bool,
}

fn inherited(widget: &PdfObject, key: &str) -> Option<PdfObject> {
    widget.get_dict_inheritable(key).ok().flatten()
}

fn leads_to(object: &PdfObject, key: &str, numbers: &HashSet<i32>) -> Result<bool> {
    let target = object.get_dict(key)?;
    Ok(target.is_some_and(|target| numbers.contains(&number(&target))))
}

fn floats(object: &PdfObject, key: &str) -> Result<Vec<f32>> {
    let Some(array) = object.get_dict(key)? else {
        return Ok(Vec::new());
    };
    (0..array.len()?)
        .map(|index| match array.get_array(index as i32)? {
            Some(value) => Ok(value.as_float()?),
            None => Ok(0.),
        })
        .collect()
}

fn around(corners: &[f32]) -> Area {
    let mut area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [x, y] in corners.as_chunks::<2>().0 {
        area = [
            area[0].min(*x),
            area[1].min(*y),
            area[2].max(*x),
            area[3].max(*y),
        ];
    }
    area
}

fn overlap(a: &Area, b: &Area) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

fn areas(annotation: &PdfObject) -> Result<Vec<Area>> {
    let rect = around(&floats(annotation, "Rect")?);
    let mut areas = Vec::new();
    if let Some(b"Redact" | b"Highlight" | b"Underline" | b"Squiggly" | b"StrikeOut") =
        name(annotation, "Subtype").as_deref()
    {
        let corners = floats(annotation, "QuadPoints")?;
        areas.extend(corners.as_chunks::<8>().0.iter().map(|line| around(line)));
    }
    if areas.is_empty() || !areas.iter().all(|area| overlap(area, &rect)) {
        areas.push(rect);
    }
    Ok(areas)
}

fn upright(page: &PdfPage) -> Result<HashMap<i32, Area>> {
    let mut shown = HashMap::new();
    let Some(back) = page.ctm()?.invert() else {
        return Ok(shown);
    };
    let mut add = |annotation: &PdfAnnotation| -> Result<()> {
        let fixed = AnnotationFlags::NO_ROTATE | AnnotationFlags::NO_ZOOM;
        if annotation.flags()?.intersects(fixed) {
            let area = annotation.bounds()?.transform(&back);
            shown.insert(annotation.xref()?, [area.x0, area.y0, area.x1, area.y1]);
        }
        Ok(())
    };
    page.annotations().try_for_each(|mark| add(&mark))?;
    page.widgets()
        .try_for_each(|field| add(field.annotation()))?;
    Ok(shown)
}

/// Sorts the annotations of `page` into what its redactions cover and what
/// they leave.
pub(super) fn find(page: &PdfPage) -> Result<Found> {
    let mut entries = Vec::new();
    if let Some(annotations) = page.object().get_dict("Annots")? {
        for index in 0..annotations.len()? {
            entries.extend(annotations.get_array(index as i32)?);
        }
    }
    let upright = upright(page)?;
    let is = |entry: &PdfObject, kind: &[u8]| name(entry, "Subtype").as_deref() == Some(kind);
    let mut redacted = Vec::new();
    for entry in entries.iter().filter(|entry| is(entry, b"Redact")) {
        redacted.extend(areas(entry)?);
    }
    let covers = |entry: &PdfObject, gone: &HashSet<i32>| -> Result<bool> {
        if is(entry, b"Redact") || gone.contains(&number(entry)) || leads_to(entry, "IRT", gone)? {
            return Ok(true);
        }
        if is(entry, b"Popup") && entry.get_dict("Parent")?.is_some() {
            return leads_to(entry, "Parent", gone);
        }
        let mut areas = areas(entry)?;
        areas.extend(upright.get(&number(entry)).filter(|_| number(entry) > 0));
        Ok(areas.iter().any(|a| redacted.iter().any(|b| overlap(a, b))))
    };
    let mut gone = HashSet::new();
    loop {
        let before = gone.len();
        for entry in &entries {
            if covers(entry, &gone)? {
                gone.insert(number(entry));
                if let Some(popup) = entry.get_dict("Popup")?
                    && is(&popup, b"Popup")
                {
                    gone.insert(number(&popup));
                }
                gone.remove(&0);
            }
        }
        if gone.len() == before {
            break;
        }
    }
    let (mut covered, mut kept) = (Vec::new(), Vec::new());
    for entry in entries {
        if covers(&entry, &gone)? {
            covered.push(entry);
        } else {
            kept.push(entry);
        }
    }
    Ok(Found {
        covered,
        kept,
        gone,
    })
}

impl Covered {
    /// Leaves on `page`, now redacted, only what the redactions did not cover.
    pub(super) fn take_off(
        &mut self,
        document: &PdfDocument,
        page: &PdfPage,
        found: Found,
    ) -> Result<()> {
        for mut entry in found.covered {
            if is_widget(&entry)? {
                self.fields = true;
                self.empty(&mut entry)?;
            }
        }
        self.gone.extend(found.gone);
        let mut page = page.object();
        if found.kept.is_empty() {
            return page.dict_delete("Annots").map_err(Error::from);
        }
        let mut kept = document.new_array()?;
        for entry in found.kept {
            kept.array_push(entry)?;
        }
        page.dict_put("Annots", kept).map_err(Error::from)
    }

    fn empty(&mut self, widget: &mut PdfObject) -> Result<()> {
        let ticks = inherited(widget, "FT")
            .is_some_and(|kind| kind.as_name().is_ok_and(|kind| kind == b"Btn"));
        if !ticks || ticked(widget)? {
            let owner = value_owner(widget)?;
            if owner.is_dict()? && number(&owner) > 0 && number(&owner) != number(widget) {
                self.emptied.insert(number(&owner));
            }
            let mut holder = Some(widget.try_clone()?);
            for _ in 0..FIELD_DEPTH {
                let Some(mut field) = holder else { break };
                if let Some(value) = field.get_dict("V")? {
                    self.values.insert(number(&value));
                }
                for key in ["V", "DV", "RV", "I"] {
                    field.dict_delete(key)?;
                }
                holder = dict(&field, "Parent")?;
            }
        }
        for key in ["V", "DV", "RV", "TU", "AS", "AP"] {
            widget.dict_delete(key)?;
        }
        Ok(())
    }

    /// Takes what was covered out of the rest of the document.
    pub(super) fn forget(mut self, document: &PdfDocument) -> Result<()> {
        if self.gone.is_empty() {
            return Ok(());
        }
        let fields = detach_fields(document, &self.gone)?;
        self.gone.extend(fields.iter().map(|field| field.object));
        self.values.remove(&0);
        forget_permits(document, &self.values)?;
        if self.fields
            && let Some(mut form) = dict(&document.catalog()?, "AcroForm")?
        {
            form.dict_delete("XFA")?;
            let flags = form.get_dict("SigFlags")?;
            form.dict_delete("SigFlags")?;
            if let Some(flags) = flags
                && is_signed(document)?
            {
                form.dict_put("SigFlags", flags)?;
            }
        }
        forget_tags(document, &self.gone)?;
        let_go(document, &self.gone)?;
        draw_emptied(document, &self.emptied)
    }
}

fn ticked(widget: &PdfObject) -> Result<bool> {
    let state = name(widget, "AS");
    if state.as_ref().is_some_and(|state| state != b"Off") {
        return Ok(true);
    }
    let value = match inherited(widget, "V") {
        Some(value) if value.is_name()? => value.as_name()?,
        Some(value) => match value.as_string() {
            Ok(words) => words.into_bytes(),
            Err(_) => value.as_bytes()?,
        },
        None => return Ok(false),
    };
    let mut states = Vec::new();
    if let Some(looks) = widget.get_dict("AP")?
        && let Some(look) = looks.get_dict("N")?
        && !look.is_stream()?
    {
        states.extend(dict_entries(&look)?.into_iter().map(|(state, _)| state));
        states.retain(|state| state != b"Off");
    }
    let own = states.contains(&value) || states.is_empty() && state.is_none();
    Ok(own && !value.is_empty() && value != b"Off")
}

fn forget_permits(document: &PdfDocument, signatures: &HashSet<i32>) -> Result<()> {
    let mut catalog = document.catalog()?;
    let Some(mut permits) = dict(&catalog, "Perms")? else {
        return Ok(());
    };
    for (key, value) in dict_entries(&permits)? {
        if value.is_some_and(|value| signatures.contains(&number(&value))) {
            permits.dict_delete(key)?;
        }
    }
    if permits.dict_len()? == 0 {
        catalog.dict_delete("Perms")?;
    }
    Ok(())
}

fn forget_tags(document: &PdfDocument, gone: &HashSet<i32>) -> Result<()> {
    if document.catalog()?.get_dict("StructTreeRoot")?.is_none() {
        return Ok(());
    }
    let mut tags = Vec::new();
    walk_objects(document, |tag, object| {
        let Some(kids) = object.get_dict("K")? else {
            return Ok(());
        };
        let mut holds = leads_to(&kids, "Obj", gone)?;
        for index in 0..kids.len()? {
            if let Some(kid) = kids.get_array(index as i32)? {
                holds |= leads_to(&kid, "Obj", gone)?;
            }
        }
        if holds {
            tags.push(tag);
        }
        Ok(())
    })?;
    for tag in tags {
        let mut around = Some(document.new_indirect(tag, 0)?);
        for _ in 0..100 {
            let Some(mut tag) = around else { break };
            for key in ["ActualText", "Alt", "E", "T"] {
                tag.dict_delete(key)?;
            }
            around = dict(&tag, "P")?;
        }
    }
    Ok(())
}

fn draw_emptied(document: &PdfDocument, emptied: &HashSet<i32>) -> Result<()> {
    if emptied.is_empty() {
        return Ok(());
    }
    for index in 0..page_count(document)? {
        let page = document.load_pdf_page(index as i32)?;
        for mut widget in page.widgets() {
            let mut object = widget.annotation().object();
            if !emptied.contains(&number(&value_owner(&object)?)) {
                continue;
            }
            if matches!(
                widget.r#type()?,
                WidgetType::Checkbox | WidgetType::RadioButton
            ) {
                object.dict_put("AS", document.new_name("Off")?)?;
                if let Some(looks) = dict(&object, "AP")? {
                    let mut looks = looks.copy_dict()?;
                    looks.dict_delete("R")?;
                    looks.dict_delete("D")?;
                    object.dict_put("AP", looks)?;
                } else {
                    object.dict_delete("AP")?;
                }
            } else {
                object.dict_delete("AP")?;
                widget.request_appearance()?;
                widget.update()?;
            }
        }
    }
    Ok(())
}
