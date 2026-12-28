use super::*;

impl PdfViewer {
    /// The page now shown, or read next, has every edit up to `order`.
    pub(super) fn show_edits(&mut self, page: usize, order: u64) {
        self.edits_shown.insert(page, order);
        self.edit
            .sent_marks
            .retain(|(on, sent, _)| *on != page || *sent > order);
    }

    /// Selects the mark an answered edit asks for, unless something else was
    /// selected meanwhile. Only an earlier answer does not count as that.
    pub(super) fn select_answered(&mut self, page: usize, sent: &Sent) {
        let Some(id) = &sent.select else { return };
        let answered =
            self.edit
                .answered_selection
                .as_ref()
                .is_some_and(|(sent_by_then, selection)| {
                    sent.order <= *sent_by_then && self.edit.selected.as_ref() == Some(selection)
                });
        if self.edit.selected == sent.selected || answered {
            let selection = (page, id.clone());
            self.edit.answered_selection = Some((self.edits_sent, selection.clone()));
            self.edit.selected = Some(selection);
        }
    }

    pub(super) fn advance_page(&mut self, page: usize, keep_words: bool) -> u32 {
        self.displays_requested.remove(&page);
        self.markup_requested.remove(&page);
        if let Some((_, image)) = self.overviews.pages.remove(&page) {
            self.overviews.visited = 0..0;
            if self.drawn_pictures.borrow().contains(&image.id()) {
                self.previews.entry(page).or_insert(image);
            }
        }
        self.previews_stale.insert(page);
        self.cancel_text(page);
        if !keep_words {
            self.texts.remove(&page);
            self.native_texts.remove(&page);
            self.ocr_pages.remove(&page);
            self.ocr_patches.remove(&page);
            self.ocr_attempted.remove(&page);
            self.ocr_in_flight.remove(&page);
            self.ocr_manual_waiting.remove(&page);
        }
        let generation = self.generations.entry(page).or_default();
        *generation += 1;
        *generation
    }
}

impl PdfViewer {
    /// The mark as it was last left, even if the page does not show that yet.
    pub fn annotation(&self, page: usize, id: &str) -> Option<&Annotation> {
        let shown = self
            .markup
            .get(&page)?
            .annotations
            .iter()
            .find(|annotation| annotation.id == id)?;
        Some(self.latest(page, shown))
    }

    pub(in crate::pdf::viewer::editing) fn latest<'a>(
        &'a self,
        page: usize,
        shown: &'a Annotation,
    ) -> &'a Annotation {
        self.edit
            .sent_marks
            .iter()
            .find(|(on, _, sent)| *on == page && sent.id == shown.id)
            .map_or(shown, |(_, _, sent)| sent)
    }

    pub fn selected_annotation(&self) -> Option<(usize, &Annotation)> {
        let (page, id) = self.edit.selected.as_ref()?;
        Some((*page, self.annotation(*page, id)?))
    }
}
