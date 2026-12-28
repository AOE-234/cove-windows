//! Springs an element into place when it first appears, growing from
//! slightly smaller.

use iced::advanced::layout::Layout;
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::mouse::Cursor;
use iced::{Element, Event, Rectangle, Theme, Transformation, window};

use super::motion::{Motion, Spring};

pub struct Enter<'a, Message> {
    content: Element<'a, Message>,
    scale: f32,
}

/// `content`, growing from `scale` of its size about its centre.
pub fn enter<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    scale: f32,
) -> Enter<'a, Message> {
    Enter {
        content: content.into(),
        scale,
    }
}

struct State {
    /// 0 at the start position, 1 in place.
    progress: Spring,
}

impl<Message> Enter<'_, Message> {
    fn transformation(&self, state: &State, bounds: Rectangle) -> Transformation {
        let remaining = 1.0 - state.progress.value;
        let factor = 1.0 - (1.0 - self.scale) * remaining;
        let centre = bounds.center();
        Transformation::translate(centre.x, centre.y)
            * Transformation::scale(factor)
            * Transformation::translate(-centre.x, -centre.y)
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, iced::Renderer> for Enter<'a, Message> {
    crate::delegate_widget!(
        self.content,
        Message => children, diff, size, size_hint, layout, operate, mouse_interaction, overlay
    );

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let mut progress = Spring::new(0.0, Motion::DEFAULT_SPATIAL).precision(0.002);
        progress.go_to(1.0);
        tree::State::new(State { progress })
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if !state.progress.is_settled() {
            if let Event::Window(window::Event::RedrawRequested(now)) = event {
                state.progress.advance(*now);
            }
            shell.request_redraw();
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let state = tree.state.downcast_ref::<State>();
        let draw = |renderer: &mut iced::Renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        };
        if state.progress.is_settled() {
            draw(renderer);
            return;
        }
        let bounds = layout.bounds();
        let transformation = self.transformation(state, bounds);
        renderer.with_layer(*viewport, |renderer| {
            renderer.with_transformation(transformation, draw);
        });
    }
}

impl<'a, Message: 'a> std::convert::From<Enter<'a, Message>> for Element<'a, Message> {
    fn from(enter: Enter<'a, Message>) -> Self {
        Element::new(enter)
    }
}
