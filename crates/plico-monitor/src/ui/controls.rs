use plico::SvgAsset;
use plico_tree::prelude::*;
use plico_tree::widgets::{Button, Text};

use super::motion::Motion;
use super::palette::Palette;

pub struct Controls;

impl Controls {
    pub fn label(label: &str) -> Text<'_> {
        text(label)
            .font_family(Palette::FAMILY)
            .font_size(Palette::LABEL)
    }

    pub fn tick(label: &str) -> Text<'_> {
        Self::label(label)
            .font_size(Palette::TICK)
            .color(Color::Muted)
    }

    pub fn action(label: &str) -> Button<'_> {
        button_base(label)
            .radius(Palette::CONTROL_RADIUS)
            .hover_background(Color::ControlHover)
            .pressed_background(Color::ControlPressed)
            .animate_style(Motion::control())
            .align(Align::Center)
    }

    #[component]
    pub fn tool(ui: &mut Ui, name: &str, icon: &SvgAsset) -> bool {
        Self::action(name)
            .size(30., 30.)
            .tooltip(name.to_owned())
            .center()
            .show_children(ui, |ui| {
                svg(icon).size(16., 16.).color(Color::Muted).show(ui);
            })
            .response
            .clicked()
    }
}
