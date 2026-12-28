use super::*;

impl Prev {
    /// File > Share chose a service for the front window's file: its
    /// edits are written first, text being typed included, and the file
    /// handed over once they are ([`Self::settle_share`]). `pending` is the
    /// file the menu was opened on.
    pub fn save_for_share(&mut self, pending: Option<PathBuf>) -> Task<Message> {
        let doc = pending
            .as_deref()
            .map_or_else(|| self.front_doc(), |path| self.front_tab_showing(path));
        let Some((id, path)) = doc.and_then(|id| {
            let shown = self.tab(id)?.content.share_path(false)?;
            let path = pending.as_deref().unwrap_or(shown);
            Some((id, path.to_path_buf()))
        }) else {
            prev::share::drop_pending();
            return Task::none();
        };
        let saving = self.start_saving(id);
        self.close_waits += 1;
        let wait = self.close_waits;
        self.share_wait = Some(ShareWait {
            doc: id,
            requested_path: path.clone(),
            path,
            ticket: wait,
            checking_disk: false,
        });
        let limit = Task::perform(prev::bg::delay(CLOSE_WAIT), move |_| {
            Message::ShareWaitOver(id, wait)
        });
        Task::batch([saving, limit])
    }

    /// Once the window File > Share waits for has written its edits, the
    /// file goes to the service chosen, if Share still permits it; if a
    /// write failed, nothing is shared and the window says why.
    pub(in crate::app) fn settle_share(&mut self) -> Task<Message> {
        let Some(wait) = &self.share_wait else {
            return Task::none();
        };
        let id = wait.doc;
        let ticket = wait.ticket;
        let checking_disk = wait.checking_disk;
        if self.tab(id).is_none() {
            self.share_wait = None;
            prev::share::drop_pending();
            return Task::none();
        }
        match self.save_state(id) {
            SaveState::Saved => {
                if checking_disk {
                    return Task::none();
                }
                let path = wait.path.clone();
                if let Some(pdf) = self.pdf_mut(id) {
                    let Some(document) = pdf.document() else {
                        self.share_wait = None;
                        prev::share::drop_pending();
                        return Task::none();
                    };
                    let check = document.disk_matches_opened();
                    let edits = pdf.edits();
                    self.share_wait.as_mut().unwrap().checking_disk = true;
                    return Task::perform(
                        async move { check.await.unwrap_or(false) },
                        move |matches| {
                            Message::ShareDiskChecked(id, ticket, edits, path.clone(), matches)
                        },
                    );
                }
                self.finish_share();
                Task::none()
            }
            SaveState::Owed => self.start_saving(id),
            SaveState::Saving => Task::none(),
            SaveState::Failed => {
                self.share_wait = None;
                prev::share::drop_pending();
                Task::none()
            }
        }
    }

    pub(in crate::app) fn finish_share(&mut self) {
        let Some(wait) = self.share_wait.take() else {
            return;
        };
        let known = self.tab(wait.doc).and_then(|tab| {
            let Content::Document(doc) = &tab.content else {
                return None;
            };
            let shown = tab.content.share_path(false) == Some(wait.path.as_path());
            if !shown || !doc.share_status().permits(wait.path.is_file()) {
                return None;
            }
            // A file this tab has read nothing of yet is taken as it is.
            doc.known_file(&wait.path)
                .or_else(|| prev_store::trash::identity(&wait.path))
        });
        if let Some(known) = known {
            prev::share::share_pending(&wait.requested_path, &wait.path, &known);
        } else {
            prev::share::drop_pending();
        }
    }
}
