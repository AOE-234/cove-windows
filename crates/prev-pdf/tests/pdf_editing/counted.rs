use super::*;

struct Counting(Arc<AtomicUsize>);

impl Engine for Counting {
    fn open(&self, path: &Path) -> Result<Box<dyn Document>> {
        let document = MupdfEngine.open(path)?;
        Ok(Box::new(StubSave(
            document,
            Vec::new(),
            true,
            Arc::clone(&self.0),
        )))
    }

    fn open_bytes(&self, bytes: &[u8]) -> Result<Box<dyn Document>> {
        MupdfEngine.open_bytes(bytes)
    }
}

fn book(pages: usize) -> Vec<u8> {
    let kids: String = (0..pages)
        .map(|page| format!("{} 0 R ", 4 + 2 * page))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>").into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    for page in 0..pages {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents {} 0 R \
/Resources << /Font << /F1 3 0 R >> >> >>",
                5 + 2 * page
            )
            .into_bytes(),
        );
        let words = format!("BT /F1 12 Tf 20 200 Td (thesis {page}) Tj ET");
        objects.push(stream_object("", words.as_bytes()));
    }
    assemble_pdf(&objects)
}

fn matches(handle: &DocumentHandle, needle: &str) -> usize {
    let events = block_on(
        handle
            .search(needle.into(), Ticket::new())
            .collect::<Vec<_>>(),
    );
    let found = events
        .iter()
        .filter(|event| matches!(event, SearchEvent::Matches { .. }));
    found.count()
}

#[test]
fn find_opens_a_page_again_only_when_a_mark_changed_it() {
    const PAGES: usize = 70;
    let dir = tempfile::tempdir().unwrap();
    let path = write_file(&dir, "book.pdf", &book(PAGES));
    let opens = Arc::new(AtomicUsize::new(0));
    let (handle, opened) = DocumentHandle::open(Arc::new(Counting(Arc::clone(&opens))), path);
    flatten(block_on(opened)).unwrap();
    let opened = |needle: &str, found: usize| {
        assert_eq!(matches(&handle, needle), found, "{needle}");
        opens.swap(0, Ordering::SeqCst)
    };
    assert_eq!(opened("the", PAGES), PAGES);
    let mut opened_again = vec![opened("thes", PAGES), opened("thesis 6", 11)];
    edit_doc(&handle, 0, Edit::Add(note("Good", 30.), None));
    opened_again.extend([opened("absent", 0), opened("thesis", PAGES)]);
    assert_eq!(opened_again, [0, 0, 1, 0]);
}

#[test]
fn a_save_that_swaps_or_turns_pages_never_replaces_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = book(3);
    let changed = |change: fn(&mut dyn Document)| {
        let mut document = MupdfEngine.open_bytes(&bytes).unwrap();
        change(document.as_mut());
        document.save().unwrap()
    };
    for (written, kept) in [
        (changed(|_| {}), true),
        (changed(|document| document.move_page(0, 2).unwrap()), false),
        (
            changed(|document| document.rotate_page(1, 2).unwrap()),
            false,
        ),
        (
            changed(|document| document.rotate_page(1, 1).unwrap()),
            false,
        ),
    ] {
        let path = write_file(&dir, "pages.pdf", &bytes);
        let engine = Arc::new(StubSaveEngine(Some(written.clone())));
        let (handle, opened) = DocumentHandle::open(engine, path.clone());
        flatten(block_on(opened)).unwrap();
        let size = Rect::new(5., 5., 9., 9.);
        let mark = Annotation::new(new_id(), Kind::Square, size);
        let removed = edit_doc(&handle, 0, Edit::Add(mark.clone(), None));
        assert!(removed.is_none());
        edit_doc(&handle, 0, Edit::Remove(mark.id));
        let writes = Arc::new(AtomicUsize::new(0));
        let result = flatten(block_on(
            handle.save(counting_writer(&writes, path.clone())),
        ));
        assert_eq!(
            (result.is_ok(), writes.load(Ordering::SeqCst) == 1),
            (kept, kept)
        );
        let expected = if kept { &written } else { &bytes };
        assert_eq!(&std::fs::read(&path).unwrap(), expected);
    }
}
