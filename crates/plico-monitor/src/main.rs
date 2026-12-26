//! Native Plico frontend. NSH and Plico share the Linux sampling and process models.
mod telemetry;
mod ui;

use std::mem;
use std::time::Duration;

use plico::{KeyEvent, Modifiers, Shortcut};
use plico_desktop::{
    DesktopError, DesktopServices, EffectQueue, EffectRequest, WindowBackground, WindowOptions,
};
use plico_tree::prelude::*;
use telemetry::{Data, Sampler};
use ui::palette::Palette;
use ui::{Dashboard, Tables};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Page {
    #[default]
    Resources,
    Processes,
    Filesystems,
}

struct Settings {
    palette: Palette,
    seconds: u64,
    points: usize,
    smooth: bool,
    stacked: bool,
    log_memory: bool,
    network_bits: bool,

    divide_cpu: bool,
    all_mounts: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            palette: Palette::Dark,
            seconds: 1,
            points: 60,
            smooth: true,
            stacked: false,
            log_memory: false,
            network_bits: false,

            divide_cpu: true,
            all_mounts: false,
        }
    }
}

impl Settings {
    fn period(&self) -> Duration {
        Duration::from_secs(self.seconds)
    }
}

#[derive(Default)]
struct Monitor {
    prefs: Settings,
    data: Data,
    page: Page,
    refresh: bool,
    settings_open: bool,

    dashboard: Dashboard,
    tables: Tables,
    effects: EffectQueue,
}

impl TreeView for Monitor {
    fn theme(&self) -> Theme {
        self.prefs.palette.theme()
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effects.pop()
    }

    fn on_unhandled_key(&mut self, key: &KeyEvent, _: Duration) -> bool {
        if self.settings_open {
            return false;
        }

        let alt = |key_name| Shortcut::new(key_name, Modifiers::ALT).matches(key);
        let plain = |key_name| Shortcut::new(key_name, Modifiers::empty()).matches(key);

        if alt("r") {
            self.page = Page::Resources;
        } else if alt("p") {
            self.page = Page::Processes;
        } else if alt("f") {
            self.page = Page::Filesystems;
        } else if Shortcut::primary("r").matches(key) || plain("F5") {
            self.refresh = true;
        } else if Shortcut::primary(",").matches(key) {
            self.settings_open = true;
        } else if Shortcut::primary("f").matches(key) {
            self.page = Page::Processes;
            self.tables.toggle_search();
        } else if self.page == Page::Processes && plain("Escape") {
            return self.tables.escape();
        } else {
            return false;
        }

        true
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        ui.local_async(Sampler::start, |sampler, ui| {
            sampler.poll(
                ui,
                &mut self.data,
                self.page,
                &self.prefs,
                mem::take(&mut self.refresh),
            );
        });

        self.shell(ui);
    }
}

fn main() -> Result<(), DesktopError> {
    plico_desktop::with_private_gpu_queue(run)
}

fn run() -> Result<(), DesktopError> {
    let options = WindowOptions::new()
        .title("系统监视器 · Plico")
        .custom_header_bar(true)
        .background(WindowBackground::Transparent)
        .corner_radius(Palette::RADIUS as u32)
        .initial_inner_size(1720, 999)
        .min_inner_size(840, 560)
        .centered(true);

    plico_desktop::run_tree_with_services(
        Monitor::default(),
        options,
        DesktopServices::interactive(),
    )
}

#[cfg(test)]
mod tests;
