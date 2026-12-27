//! What Find has read, to pass over the pages that cannot hold the next query
//! and to match the others again: opening a page costs far more than looking.
//! The letters of every page stay, and the laid out text of as many as fit in
//! [`KEPT`] bytes. `needs_reading` is whether the picture of a page is read too
//! when its words do not match.

use super::*;

const KEPT: usize = 32 << 20;

pub(super) type ReadWords = Arc<Mutex<Pages>>;

pub(super) fn lock(words: &ReadWords) -> std::sync::MutexGuard<'_, Pages> {
    words.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[derive(Default)]
pub(super) struct Pages {
    pages: HashMap<usize, Arc<PageWords>>,
    kept: usize,
}

pub(super) struct PageWords {
    pub letters: String,
    pub needs_reading: bool,
    pub text: Option<Arc<TextLayout>>,
}

impl PageWords {
    pub fn read(text: Arc<TextLayout>) -> Self {
        Self {
            letters: text.letters(),
            needs_reading: text.needs_reading(false),
            text: Some(text),
        }
    }

    fn bytes(&self) -> usize {
        let lines = self.text.iter().flat_map(|text| &text.lines);
        lines
            .map(|line| size_of_val(line) + size_of_val(&line.chars[..]))
            .sum()
    }
}

impl Pages {
    pub fn get(&self, page: usize) -> Option<Arc<PageWords>> {
        self.pages.get(&page).cloned()
    }

    pub fn insert(&mut self, page: usize, mut words: PageWords) {
        let bytes = words.bytes();
        if self.kept + bytes > KEPT {
            words.text = None;
        } else {
            self.kept += bytes;
        }
        if let Some(old) = self.pages.insert(page, Arc::new(words)) {
            self.kept -= old.bytes();
        }
    }

    /// A new list, for after `edit` on `page`. A reader still busy with that page
    /// as it was adds its words to the old one. Filling in a field can draw the
    /// fields of every page anew.
    pub fn after(&self, edit: &Edit, page: usize) -> ReadWords {
        if matches!(edit, Edit::SetField { .. }) {
            return ReadWords::default();
        }
        let mut pages = self.pages.clone();
        let gone = pages.remove(&page).map_or(0, |words| words.bytes());
        let kept = self.kept - gone;
        Arc::new(Mutex::new(Self { pages, kept }))
    }
}
