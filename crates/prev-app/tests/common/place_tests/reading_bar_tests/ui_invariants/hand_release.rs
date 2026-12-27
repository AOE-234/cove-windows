use super::continuity::tall_reader;
use super::*;
use mouse::{Button::Left, Event::*, Interaction};

fn grabbed(ext: &str) -> (App, iced::Point, f32) {
    let mut app = tall_reader(ext);
    app.shortcut(Action::FitWidth);
    finish(&mut app);
    let at = app.scroller().0.center();
    move_pointer(&mut app, at);
    app.settle(vec![Event::Keyboard(keyboard::Event::ModifiersChanged(
        Modifiers::COMMAND,
    ))]);
    app.mouse(ButtonPressed(Left));
    assert_eq!(reading_cursor(&mut app), Interaction::Grabbing, "{ext}");
    let start = app.scroller().2.y;
    (app, at, start)
}

fn arrive(app: &mut App, events: &[Event]) -> f32 {
    let messages = app.pass(events);
    app.deliver(messages);
    app.scroller().2.y
}

fn let_go(app: &mut App, position: iced::Point) -> f32 {
    app.pointer = mouse::Cursor::Available(position);
    let events = [CursorMoved { position }, ButtonReleased(Left)];
    arrive(app, &events.map(Event::Mouse))
}

#[test]
fn a_page_let_go_of_in_mid_drag_keeps_its_last_move_and_glides_on() {
    for ext in ["pdf", "png", "svg", "md"] {
        let glides = || {
            let (mut app, mut at, start) = grabbed(ext);
            at.y -= 40.;
            move_pointer(&mut app, at);
            at.y -= 40.;
            let released = let_go(&mut app, at);
            assert_eq!(released - start, 80., "{ext}: lost the last move");
            let next = std::time::Instant::now() + Duration::from_millis(16);
            let frame = Event::Window(window::Event::RedrawRequested(next));
            arrive(&mut app, &[frame]) > released
        };
        // A page held still for 35 ms stays put, so a computer that pauses
        // between the move and the release may try again.
        assert!((0..3).any(|_| glides()), "{ext}: stopped dead");
    }
}

#[test]
fn a_drag_that_ends_outside_the_window_lets_the_page_go() {
    for ext in ["pdf", "png", "svg", "md"] {
        for lost in [true, false] {
            let (mut app, at, start) = grabbed(ext);
            app.pointer = mouse::Cursor::Unavailable;
            arrive(&mut app, &[Event::Mouse(CursorLeft)]);
            let stopped = if lost {
                winit::platform::buttons::forget();
                start
            } else {
                let_go(&mut app, iced::Point::new(at.x, -20.))
            };
            assert_eq!(stopped > start, !lost, "{ext}");
            for y in [60., 120.] {
                let position = iced::Point::new(at.x, at.y - y);
                app.pointer = mouse::Cursor::Available(position);
                let now = arrive(&mut app, &[Event::Mouse(CursorMoved { position })]);
                assert_eq!(now, stopped, "{ext}, lost {lost}: still held");
                assert_ne!(reading_cursor(&mut app), Interaction::Grabbing, "{ext}");
            }
        }
    }
}

#[test]
fn ctrl_let_go_of_over_settings_is_not_still_held_once_they_close() {
    let keys = |held| vec![Event::Keyboard(keyboard::Event::ModifiersChanged(held))];
    for ext in ["pdf", "png", "svg", "md"] {
        let mut app = tall_reader(ext);
        app.shortcut(Action::FitWidth);
        finish(&mut app);
        let at = app.scroller().0.center();
        move_pointer(&mut app, at);
        app.settle(keys(Modifiers::COMMAND));
        assert_eq!(reading_cursor(&mut app), Interaction::Grab, "{ext}");
        app.shortcut(Action::Settings);
        assert!(app.window().settings_open, "{ext}");
        app.settle(keys(Modifiers::empty()));
        dispatch_real_escape(&mut app);
        finish(&mut app);
        assert!(!app.window().settings_open, "{ext}");
        move_pointer(&mut app, at);
        assert_ne!(reading_cursor(&mut app), Interaction::Grab, "{ext}");
        let before = app.scroller().2;
        app.mouse(ButtonPressed(Left));
        move_pointer(&mut app, at - iced::Vector::new(0., 60.));
        app.mouse(ButtonReleased(Left));
        assert_eq!(app.scroller().2, before, "{ext}: the page moved");
    }
}
