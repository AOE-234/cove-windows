use super::*;

pub fn find_text(app: &mut App, query: &str) {
    let task = app.prev.update(Message::Pdf(
        app.doc(),
        pdf_window::Message::Viewer(PdfMessage::SearchChanged(query.into())),
    ));
    app.wait_for_load(task, "Find did not finish", &|a| {
        let search = &a.viewer().search;
        search.query.is_empty() || (search.finished && search.ocr_scanning.is_none())
    });
    app.settle(vec![]);
}

pub fn read_tool(app: &mut App, name: &str) -> serde_json::Value {
    let (tx, rx) = std::sync::mpsc::channel();
    let tx_pending = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let waiting = tx_pending.clone();
    let call = prev::control::Call::local(
        "tools/call",
        serde_json::json!({ "name": name, "arguments": {"window": tools::number(app.id)} }),
        move |result| {
            tx.send(result).unwrap();
            waiting.store(false, std::sync::atomic::Ordering::Release);
        },
    );
    let task = app.prev.run_tool_for_user(call, "fixture reader".into());
    if name == "page_text" {
        app.wait_for_load(task, "page_text did not answer", &|_| {
            !tx_pending.load(std::sync::atomic::Ordering::Acquire)
        });
    } else {
        app.absorb(task);
    }
    app.settle(vec![]);
    rx.recv_timeout(std::time::Duration::from_secs(30))
        .unwrap()
        .unwrap()["structuredContent"]
        .clone()
}
