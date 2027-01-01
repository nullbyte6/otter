//! The colors of the window, of its title bar and of the terminal, which fade from one theme
//! to another.

use std::time::{Duration, Instant};

use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::platform::windows::{Color as TitleColor, WindowExtWindows};
use slint::winit_030::winit::window::Window as WinitWindow;
use slint::{Color, ComponentHandle};

use crate::colors::{Rgb, Scheme, blend};
use crate::{AppWindow, Look};

/// How long the colors take to change.
const LENGTH: Duration = Duration::from_millis(300);

/// Colors of the bars, the panels and their text.
#[derive(Clone, Copy, PartialEq)]
pub struct Chrome {
    pub background: Rgb,
    pub bar: Rgb,
    pub hover: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
}

/// Every color that a theme decides.
#[derive(Clone, Copy, PartialEq)]
pub struct Colors {
    pub scheme: Scheme,
    pub chrome: Chrome,
}

impl Colors {
    /// The colors some way, from 0 to 1, between these and others.
    fn toward(self, other: Self, way: f32) -> Self {
        let mix = |from: Rgb, to: Rgb| blend(from, to, way);
        Self {
            scheme: self.scheme.toward(other.scheme, way),
            chrome: Chrome {
                background: mix(self.chrome.background, other.chrome.background),
                bar: mix(self.chrome.bar, other.chrome.bar),
                hover: mix(self.chrome.hover, other.chrome.hover),
                text: mix(self.chrome.text, other.chrome.text),
                muted: mix(self.chrome.muted, other.chrome.muted),
            },
        }
    }
}

/// The change from the colors that were shown to the ones that were asked for.
#[derive(Default)]
pub struct Fade {
    from: Option<Colors>,
    to: Option<Colors>,
    started: Option<Instant>,
    titled: Option<Chrome>,
}

impl Fade {
    /// The colors to show now on the way to the wanted ones, which the window takes too.
    /// The first ones, and all of them without animations, are shown at once.
    pub fn show(&mut self, window: &AppWindow, wanted: Colors, animated: bool) -> Scheme {
        if self.to != Some(wanted) {
            self.from = Some(self.now().unwrap_or(wanted));
            self.to = Some(wanted);
            self.started = Some(Instant::now());
        }
        if !animated || self.from == self.to {
            self.started = None;
        }
        let colors: Colors = self.now().unwrap_or(wanted);
        if self
            .started
            .is_some_and(|started: Instant| started.elapsed() >= LENGTH)
        {
            self.started = None;
        }
        let look: Look<'_> = window.global::<Look>();
        look.set_background(color(colors.chrome.background));
        look.set_bar(color(colors.chrome.bar));
        look.set_hover(color(colors.chrome.hover));
        look.set_text(color(colors.chrome.text));
        look.set_muted(color(colors.chrome.muted));
        window.set_cursor_color(color(colors.scheme.cursor));
        self.title(window, colors.chrome);
        colors.scheme
    }

    /// Gives the title bar the color of the toolbar and the text over it, once the window
    /// exists.
    fn title(&mut self, window: &AppWindow, chrome: Chrome) {
        if self.titled == Some(chrome) {
            return;
        }
        let shown: Option<()> = window.window().with_winit_window(|native: &WinitWindow| {
            let [red, green, blue]: Rgb = chrome.bar;
            native.set_title_background_color(Some(TitleColor::from_rgb(red, green, blue)));
            let [red, green, blue]: Rgb = chrome.text;
            native.set_title_text_color(TitleColor::from_rgb(red, green, blue));
        });
        if shown.is_some() {
            self.titled = Some(chrome);
        }
    }

    /// Whether the colors are still changing, so that more frames are needed.
    pub fn is_running(&self) -> bool {
        self.started.is_some()
    }

    /// The colors at this moment, if any were ever asked for.
    fn now(&self) -> Option<Colors> {
        let to: Colors = self.to?;
        let (Some(from), Some(started)) = (self.from, self.started) else {
            return Some(to);
        };
        let passed: f32 = (started.elapsed().as_secs_f32() / LENGTH.as_secs_f32()).min(1.0);
        Some(from.toward(to, passed * passed * (3.0 - 2.0 * passed)))
    }
}

/// A color as Slint takes it.
fn color([red, green, blue]: Rgb) -> Color {
    Color::from_rgb_u8(red, green, blue)
}
