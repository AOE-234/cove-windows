use super::*;

/// What selected text is wanted for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum TextUse {
    Copy,
    Mark(prev_pdf::annotation::TextMarkup),
    Redact,
}

impl PdfViewer {
    /// Copies the selection, loading text for pages not yet seen.
    pub fn copy_selection(&mut self) -> Task<PdfMessage> {
        let Some(selection) = self.selection() else {
            return Task::none();
        };
        self.use_text((selection, TextUse::Copy))
    }

    /// Copies or marks the text of the selection, as selected when that was
    /// asked for, once every page of it has its text, asking again for any
    /// read no longer on its way.
    pub(in crate::pdf::viewer) fn use_text(
        &mut self,
        wanted: (TextSelection, TextUse),
    ) -> Task<PdfMessage> {
        let (selection, using) = wanted;
        let missing: Vec<usize> = selection
            .pages()
            .filter(|page| !self.texts.contains_key(page))
            .collect();
        if !missing.is_empty() {
            self.pending_copy = Some(wanted);
            let mut tasks = Vec::new();
            for page in missing {
                match self.displays.get(&page).cloned() {
                    Some(display) => tasks.push(self.request_text(page, &display)),
                    None => tasks.push(self.ensure_display(page)),
                }
            }
            return Task::batch(tasks);
        }
        self.pending_copy.take_if(|waiting| {
            *waiting == wanted || (waiting.1, using) == (TextUse::Copy, TextUse::Copy)
        });
        match using {
            TextUse::Copy => self
                .selected_text_in(selection)
                .map_or_else(Task::none, iced::clipboard::write),
            TextUse::Mark(style) => self.highlight_text(selection, style),
            TextUse::Redact => self.redact_text(selection),
        }
    }

    /// Gives up what was waiting for the text of `page`, which could not be
    /// read, and says so: nothing is copied or marked rather than the
    /// selection without that page.
    pub(in crate::pdf::viewer) fn copy_failed(&mut self, page: usize) {
        let waiting = self
            .pending_copy
            .take_if(|(selection, _)| selection.pages().contains(&page));
        if let Some((_, using)) = waiting {
            let page = self.page_label(page);
            self.requests.push(Request::Notice(match using {
                TextUse::Copy => crate::fl!("pdf-copy-text-failed", page = page),
                _ => format!("Could not read the text of page {page}, so nothing was marked"),
            }));
        }
    }

    /// The selected text, from the pages whose text is loaded.
    pub fn selected_text(&self) -> Option<String> {
        self.selected_text_in(self.selection()?)
    }

    fn selected_text_in(&self, selection: TextSelection) -> Option<String> {
        let text: Vec<String> = selection
            .pages()
            .filter_map(|page| {
                Some(
                    self.texts
                        .get(&page)?
                        .text(self.page_selection_in(selection, page)?),
                )
            })
            .collect();
        (!text.is_empty()).then(|| text.join("\n"))
    }
}
