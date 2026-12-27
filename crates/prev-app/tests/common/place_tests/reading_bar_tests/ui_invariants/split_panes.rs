use super::*;
use prev_store::settings::SplitOrientation;

fn open_beside(app: &mut App, name: &str, first: bool, write: impl FnOnce(&Path)) -> DocId {
    let path = app._dir.path().join(name);
    write(&path);
    if app.window().choosing().is_none() {
        app.shortcut(Action::ToggleSplitView);
    }
    let ticket = app.window().choosing().unwrap().ticket;
    if first {
        app.send(Message::Choose(ticket, paired::Choice::Swap));
    }
    app.send(Message::Choose(
        ticket,
        paired::Choice::Files(Ok(vec![path])),
    ));
    let started = Instant::now();
    while app.window().pair().is_none() {
        assert!(started.elapsed() < Duration::from_secs(30));
        prev_test_kit::reading::pump(app);
    }
    draw_only(app, &reading_theme(false));
    finish(app);
    draw_only(app, &reading_theme(false));
    app.window().pair().unwrap().other(app.doc()).unwrap()
}

fn note_direction(app: &mut App) -> SplitOrientation {
    let doc = app.doc();
    app.prev.markdown_mut(doc).unwrap().split_orientation()
}

fn preview_shows_text(app: &mut App, direction: SplitOrientation) -> bool {
    let image = reading_image(app, false);
    let (scale, wide) = (image.width() as f32 / app.size.width, app.size.width);
    app.scrollers().into_iter().any(|(view, _, _)| {
        let placed = match direction {
            SplitOrientation::Vertical => view.x > 0.4 * wide && view.width < 0.6 * wide,
            SplitOrientation::Horizontal => view.x < 1. && view.width > 0.9 * wide,
        };
        let pixel = |x: f32, y: f32| *image.get_pixel((x * scale) as u32, (y * scale) as u32);
        let paper = pixel(view.x + 4., view.y + 4.);
        let ink = (0..200).any(|down| {
            (4..200).any(|across| pixel(view.x + across as f32, view.y + 4. + down as f32) != paper)
        });
        placed && ink
    })
}

fn press_direction(app: &mut App) -> SplitOrientation {
    let at = label_bounds(app, "Preview").unwrap().center();
    toolbar_click(app, at + iced::Vector::new(53., 0.));
    finish(app);
    note_direction(app)
}

fn edit_in_split(app: &mut App) {
    app.shortcut(Action::EditMarkdown);
    finish(app);
    toolbar_click_label(app, "Split");
    finish(app);
}

#[test]
fn the_note_editor_turns_its_own_split_and_leaves_split_view_alone() {
    use SplitOrientation::{Horizontal, Vertical};
    let mut app = markdown_app(1000.);
    edit_in_split(&mut app);
    assert!(preview_shows_text(&mut app, Vertical));
    for to in [Horizontal, Vertical, Horizontal] {
        assert_eq!(press_direction(&mut app), to);
        assert!(app.window().comparison_state.is_none(), "{to:?}");
        assert!(preview_shows_text(&mut app, to), "{to:?}");
    }
    app.frame(TITLE_BAR, Size::new(800., 700.), false);
    finish(&mut app);
    assert_eq!(
        press_direction(&mut app),
        Horizontal,
        "no button when narrow"
    );
    assert!(label_bounds(&mut app, "Split").is_some());
    assert!(preview_shows_text(&mut app, Horizontal));

    let mut app = markdown_app(1000.);
    app.send_markdown(prev::markdown::Message::ToggleSplitOrientation(Horizontal));
    let write = |path: &Path| std::fs::write(path, "Beside").unwrap();
    open_beside(&mut app, "Beside.md", false, write);
    edit_in_split(&mut app);
    let before = note_direction(&mut app);
    for to in [before.toggled(), before] {
        assert_eq!(press_direction(&mut app), to);
        assert_eq!(app.prev.menu_state().split_active, Some(Horizontal));
    }
}
