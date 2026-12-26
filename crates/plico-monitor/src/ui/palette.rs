//! Both frontends read the same design tokens from the checked-in theme.
use std::sync::LazyLock;

use plico_tree::prelude::{Color, Theme};
use serde_json::Value;
use tiny_skia::Color as Ink;

static TOKENS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../theme.json")).expect("invalid theme.json")
});

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Palette {
    Light,
    Dark,
}

impl Palette {
    pub const RADIUS: f32 = 8.;
    pub const CONTROL_RADIUS: f32 = 5.;
    pub const LABEL: f32 = 12.;
    pub const TITLE: f32 = 13.;
    pub const TICK: f32 = 10.5;
    pub const FAMILY: &str = "Noto Sans CJK SC";

    fn rgb(self, token: &str) -> u32 {
        let mode = if self == Self::Light { "light" } else { "dark" };
        let value = TOKENS["cssVars"][mode][token]
            .as_str()
            .unwrap_or_else(|| panic!("missing {mode}.{token}"));

        u32::from_str_radix(value.trim_start_matches('#'), 16).expect("invalid color")
    }

    pub fn color(self, token: &str) -> Color {
        Color::Literal(self.rgb(token))
    }

    pub fn cpu(index: usize) -> &'static str {
        const CORES: [&str; 12] = [
            "cpu-0", "cpu-1", "cpu-2", "cpu-3", "cpu-4", "cpu-5", "cpu-6", "cpu-7", "cpu-8",
            "cpu-9", "cpu-10", "cpu-11",
        ];

        CORES[index % CORES.len()]
    }

    pub fn ink(self, token: &str, opacity: f32) -> Ink {
        let [_, r, g, b] = self.rgb(token).to_be_bytes();

        Ink::from_rgba8(r, g, b, (opacity * 255.).round() as u8)
    }

    pub fn theme(self) -> Theme {
        Theme {
            surface: self.rgb("background"),
            panel: self.rgb("card"),
            foreground: self.rgb("foreground"),
            muted: self.rgb("muted-foreground"),
            accent: self.rgb("primary"),
            on_accent: self.rgb("primary-foreground"),
            selection: self.rgb("accent"),
            control: self.rgb("secondary"),
            control_hover: self.rgb("accent"),
            control_pressed: self.rgb("border"),
            border: self.rgb("border"),
            focus: self.rgb("ring"),
            ..if self == Self::Light {
                Theme::light()
            } else {
                Theme::dark()
            }
        }
    }
}
