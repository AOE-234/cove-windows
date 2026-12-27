//! A switch that turns something on or off.
use crate::core::border::{self, Border};
use crate::core::layout;
use crate::core::mouse;
use crate::core::renderer;
use crate::core::time::Instant;
use crate::core::widget::tree::{self, Tree};
use crate::core::window;
use crate::core::{
    Background, Clipboard, Color, Element, Event, Layout, Length, Pixels,
    Point, Rectangle, Shell, Size, Theme, Widget,
};

use std::cell::Cell;

thread_local! {
    static GLIDES: Cell<bool> = const { Cell::new(true) };
}

/// Turns the glide of every switch off, for Reduced Motion.
pub fn set_glide_allowed(allowed: bool) {
    GLIDES.set(allowed);
}

/// A switch that turns something on or off.
pub struct Toggler<'a, Message, Theme = crate::Theme>
where
    Theme: Catalog,
{
    is_toggled: bool,
    on_toggle: Option<Box<dyn Fn(bool) -> Message + 'a>>,
    size: f32,
    class: Theme::Class<'a>,
    last_status: Option<Status>,
}

impl<'a, Message, Theme> Toggler<'a, Message, Theme>
where
    Theme: Catalog,
{
    /// Creates a new [`Toggler`] that is on or off.
    pub fn new(is_toggled: bool) -> Self {
        Toggler {
            is_toggled,
            on_toggle: None,
            size: 16.0,
            class: Theme::default(),
            last_status: None,
        }
    }

    /// Sets the message that should be produced when a user toggles
    /// the [`Toggler`].
    ///
    /// If this method is not called, the [`Toggler`] will be disabled.
    pub fn on_toggle(
        mut self,
        on_toggle: impl Fn(bool) -> Message + 'a,
    ) -> Self {
        self.on_toggle = Some(Box::new(on_toggle));
        self
    }

    /// Sets the message that should be produced when a user toggles
    /// the [`Toggler`], if `Some`.
    ///
    /// If `None`, the [`Toggler`] will be disabled.
    pub fn on_toggle_maybe(
        mut self,
        on_toggle: Option<impl Fn(bool) -> Message + 'a>,
    ) -> Self {
        self.on_toggle = on_toggle.map(|on_toggle| Box::new(on_toggle) as _);
        self
    }

    /// Sets the size of the [`Toggler`].
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into().0;
        self
    }

    /// Sets the style of the [`Toggler`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Toggler<'_, Message, Theme>
where
    Theme: Catalog,
    Renderer: crate::core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Knob>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Knob::resting(self.is_toggled))
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(2.0 * self.size, self.size))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let knob = tree.state.downcast_mut::<Knob>();
            if knob.advance(self.is_toggled, layout.position(), *now) {
                shell.request_redraw();
            }
        }

        let Some(on_toggle) = &self.on_toggle else {
            return;
        };

        let is_toggled = self.is_toggled;
        let is_over = cursor.is_over(layout.bounds());

        if is_over
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            )
        {
            shell.publish(on_toggle(!is_toggled));
            shell.capture_event();
        }

        let status = if is_over {
            Status::Hovered { is_toggled }
        } else {
            Status::Active { is_toggled }
        };

        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            self.last_status = Some(status);
        } else if self.last_status.is_some_and(|last| last != status) {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            mouse::Interaction::default()
        } else if self.on_toggle.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::NotAllowed
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let status = self.last_status.unwrap_or(Status::Disabled {
            is_toggled: self.is_toggled,
        });
        let on = tree.state.downcast_ref::<Knob>().shown(self.is_toggled);
        let style = if on == 0.0 || on == 1.0 {
            theme.style(&self.class, status)
        } else {
            let at = |on| theme.style(&self.class, status.with_toggled(on));
            at(false).mix(at(true), on)
        };

        let bounds = layout.bounds();
        let border_radius = style
            .border_radius
            .unwrap_or_else(|| border::Radius::new(bounds.height / 2.0));

        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    radius: border_radius,
                    width: style.background_border_width,
                    color: style.background_border_color,
                },
                ..renderer::Quad::default()
            },
            style.background,
        );

        let padding = style.padding_ratio * bounds.height;
        // The knob rests on whole points and grows smoothly on its way there.
        let padding = if on == 0.0 || on == 1.0 {
            padding.round()
        } else {
            padding
        };
        let side = bounds.height - (2.0 * padding);

        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: bounds.x + padding + (bounds.width - bounds.height) * on,
                    y: bounds.y + padding,
                    width: side,
                    height: side,
                },
                border: Border {
                    radius: border_radius,
                    width: style.foreground_border_width,
                    color: style.foreground_border_color,
                },
                ..renderer::Quad::default()
            },
            style.foreground,
        );
    }
}

impl<'a, Message, Theme, Renderer> From<Toggler<'a, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: crate::core::Renderer + 'a,
{
    fn from(toggler: Toggler<'a, Message, Theme>) -> Self {
        Element::new(toggler)
    }
}

/// How long the knob takes across, as the pill of a segmented control.
const ACROSS: f32 = 0.12;

/// Where the knob is, from 0 (off) to 1 (on).
struct Knob {
    on: bool,
    /// The switch's place. Another setting put in this one's place, as when
    /// a tab changes, has a different one and does not glide.
    at: Option<Point>,
    from: f32,
    since: Option<Instant>,
    value: f32,
}

impl Knob {
    fn resting(on: bool) -> Self {
        Self {
            on,
            at: None,
            from: 0.0,
            since: None,
            value: f32::from(on),
        }
    }

    /// Moves on to `now`. Returns whether another frame is needed.
    fn advance(&mut self, on: bool, at: Point, now: Instant) -> bool {
        let same = self.at.replace(at) == Some(at);
        if !same || !GLIDES.get() {
            *self = Self { at: self.at, ..Self::resting(on) };
            return false;
        }
        if self.on != on {
            self.on = on;
            self.from = self.value;
            self.since = Some(now);
        }
        let Some(since) = self.since else {
            return false;
        };
        // The first frame already shows a 120th of a second of the move.
        let passed = now.saturating_duration_since(since).as_secs_f32();
        let t = ((passed + 1.0 / 120.0) / ACROSS).min(1.0);
        self.value =
            mix(self.from, f32::from(on), 1.0 - (1.0 - t).powi(3));
        if t >= 1.0 {
            self.since = None;
        }
        self.since.is_some()
    }

    /// What to draw: the final place unless a glide to `on` is under way.
    fn shown(&self, on: bool) -> f32 {
        if self.since.is_some() && self.on == on {
            self.value
        } else {
            f32::from(on)
        }
    }
}

fn mix(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn mix_colors(from: Color, to: Color, t: f32) -> Color {
    Color {
        r: mix(from.r, to.r, t),
        g: mix(from.g, to.g, t),
        b: mix(from.b, to.b, t),
        a: mix(from.a, to.a, t),
    }
}

fn mix_fills(from: Background, to: Background, t: f32) -> Background {
    match (from, to) {
        (Background::Color(from), Background::Color(to)) => {
            Background::Color(mix_colors(from, to, t))
        }
        _ => to,
    }
}

/// The possible status of a [`Toggler`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The [`Toggler`] can be interacted with.
    Active {
        /// Indicates whether the [`Toggler`] is toggled.
        is_toggled: bool,
    },
    /// The [`Toggler`] is being hovered.
    Hovered {
        /// Indicates whether the [`Toggler`] is toggled.
        is_toggled: bool,
    },
    /// The [`Toggler`] is disabled.
    Disabled {
        /// Indicates whether the [`Toggler`] is toggled.
        is_toggled: bool,
    },
}

impl Status {
    fn with_toggled(self, is_toggled: bool) -> Self {
        match self {
            Status::Active { .. } => Status::Active { is_toggled },
            Status::Hovered { .. } => Status::Hovered { is_toggled },
            Status::Disabled { .. } => Status::Disabled { is_toggled },
        }
    }
}

/// The appearance of a toggler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background [`Color`] of the toggler.
    pub background: Background,
    /// The width of the background border of the toggler.
    pub background_border_width: f32,
    /// The [`Color`] of the background border of the toggler.
    pub background_border_color: Color,
    /// The foreground [`Color`] of the toggler.
    pub foreground: Background,
    /// The width of the foreground border of the toggler.
    pub foreground_border_width: f32,
    /// The [`Color`] of the foreground border of the toggler.
    pub foreground_border_color: Color,
    /// The text [`Color`] of the toggler.
    pub text_color: Option<Color>,
    /// The border radius of the toggler.
    ///
    /// If `None`, the toggler will be perfectly round.
    pub border_radius: Option<border::Radius>,
    /// The ratio of separation between the background and the toggle in relative height.
    pub padding_ratio: f32,
}

impl Style {
    /// Between the look of a switch that is off and `on`'s.
    fn mix(self, on: Self, t: f32) -> Self {
        Self {
            background: mix_fills(self.background, on.background, t),
            background_border_color: mix_colors(
                self.background_border_color,
                on.background_border_color,
                t,
            ),
            foreground: mix_fills(self.foreground, on.foreground, t),
            padding_ratio: mix(self.padding_ratio, on.padding_ratio, t),
            ..on
        }
    }
}

/// The theme catalog of a [`Toggler`].
pub trait Catalog: Sized {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class with the given status.
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}

/// A styling function for a [`Toggler`].
///
/// This is just a boxed closure: `Fn(&Theme, Status) -> Style`.
pub type StyleFn<'a, Theme> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// The default style of a [`Toggler`].
pub fn default(theme: &Theme, status: Status) -> Style {
    let palette = theme.extended_palette();

    let background = match status {
        Status::Active { is_toggled } | Status::Hovered { is_toggled } => {
            if is_toggled {
                palette.primary.base.color
            } else {
                palette.background.strong.color
            }
        }
        Status::Disabled { is_toggled } => {
            if is_toggled {
                palette.background.strong.color
            } else {
                palette.background.weak.color
            }
        }
    };

    let foreground = match status {
        Status::Active { is_toggled } => {
            if is_toggled {
                palette.primary.base.text
            } else {
                palette.background.base.color
            }
        }
        Status::Hovered { is_toggled } => {
            if is_toggled {
                Color {
                    a: 0.5,
                    ..palette.primary.base.text
                }
            } else {
                palette.background.weak.color
            }
        }
        Status::Disabled { .. } => palette.background.weakest.color,
    };

    Style {
        background: background.into(),
        foreground: foreground.into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        text_color: None,
        border_radius: None,
        padding_ratio: 0.1,
    }
}
