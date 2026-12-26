use monitor_sys::{ResourceSnapshot, TelemetryFormat};
use plico_tree::prelude::*;

use super::chart::{Metric, Plot};
use super::controls::Controls;
use super::icons;
use super::palette::Palette;
use crate::Settings;

pub struct Dashboard {
    expanded: [bool; 4],
    plots: [Plot; 4],
    highlighted: Option<usize>,
}

impl Default for Dashboard {
    fn default() -> Self {
        Self {
            expanded: [true, true, true, false],
            plots: Default::default(),
            highlighted: None,
        }
    }
}

struct Layout {
    content: f32,
    per_row: usize,
    footer: [f32; 4],
    plot: f32,
}

impl Layout {
    fn new([width, height]: [f32; 2], cores: usize, expanded: [bool; 4]) -> Self {
        let content = (width - 50.).max(1.);
        let per_row = (((content + 6.) / 136.).floor() as usize).max(1);
        let rows = cores.max(1).div_ceil(per_row);
        let footer = [rows as f32 * 24. - 3., 57., 41., 18.];
        let mut fixed = 20. + 3. * 8. + 4. * 35.;
        let mut count = 0;

        for (active, footer_h) in expanded.into_iter().zip(footer) {
            if active {
                fixed += 16. + 17. + 6. + footer_h;
                count += 1;
            }
        }

        let plot = ((height - fixed - 1.) / count.max(1) as f32)
            .floor()
            .max(64.);

        Self {
            content,
            per_row,
            footer,
            plot,
        }
    }
}

impl Dashboard {
    #[component]
    #[rustfmt::skip]
    pub fn show(&mut self, ui: &mut Ui, data: &ResourceSnapshot, prefs: &Settings, size: [f32; 2]) {
        let layout = Layout::new(size, data.core_count, self.expanded);
        let palette = prefs.palette;

        scroll().size(size[0], size[1]).aria_label("资源监视").show(ui, |ui| {
            column().width_full().padding_x(12.).padding_y(10.).gap(8.).show(ui, |ui| {
                for (i, metric) in Metric::ALL.into_iter().enumerate() {
                    let open = self.expanded[i];
                    let border = if open { palette.color("primary").with_alpha(0.52) } else { Color::Border };
                    let body = layout.plot + 39. + layout.footer[i];
                    let h = if open { 35. + body } else { 35. };

                    column().key(metric).width_full().height(h).shrink(0.).background(Color::Panel)
                        .radius(Palette::RADIUS).border(1., border).show(ui, |ui| {
                            let summary = Self::summary(metric, data, prefs);
                            let header = Controls::action(metric.name()).width_full().height(33.).shrink(0.)
                                .padding_x(14.).gap(8.).background(palette.color("sidebar"))
                                .toggle_state(open).show_children(ui, |ui| {
                                    let glyph = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };

                                    svg(glyph).size(14., 14.)
                                        .color(if open { Color::Accent } else { Color::Muted }).show(ui);
                                    Controls::label(metric.name()).font_size(Palette::TITLE).weight(650)
                                        .show(ui);
                                    spacer().show(ui);
                                    Controls::label(&summary).color(Color::Muted).show(ui);
                                });

                            if header.response.clicked() {
                                self.expanded[i] = !open;

                                if metric == Metric::Cpu {
                                    self.highlighted = None;
                                }

                                ui.request_rebuild();
                            }

                            if open {
                                column().height(body).width_full().padding_x(12.).padding_y(8.)
                                    .gap(6.).show(ui, |ui| {
                                        self.plots[i].show(ui, metric, data, prefs,
                                            [layout.content, layout.plot], self.highlighted);

                                        match metric {
                                            Metric::Cpu => self.legend(ui, data, palette, layout.per_row),

                                            Metric::Memory => {
                                                Self::memory(ui, data, palette)
                                            }

                                            Metric::Network => {
                                                Self::network(ui, data, prefs)
                                            }

                                            Metric::Disk => Self::disk(ui, data, palette),
                                        }
                                    });
                            }
                        });
                }
            });
        });
    }

    fn summary(metric: Metric, data: &ResourceSnapshot, prefs: &Settings) -> String {
        let memory = data.memory;

        match metric {
            Metric::Cpu => format!(
                "总计 {:.1}%  ·  {} 核心",
                data.cpu_total_percent, data.core_count
            ),

            Metric::Memory => format!(
                "内存 {:.1}%  ·  交换 {:.1}% ({} / {})",
                memory.used_percent(),
                memory.swap_percent(),
                TelemetryFormat::bytes(memory.used_bytes, true),
                TelemetryFormat::bytes(memory.total_bytes, true)
            ),

            Metric::Network => format!(
                "↓ {}  ↑ {}",
                TelemetryFormat::rate(data.net_rx_rate, true, prefs.network_bits),
                TelemetryFormat::rate(data.net_tx_rate, true, prefs.network_bits)
            ),

            Metric::Disk => format!(
                "读 {}  写 {}",
                TelemetryFormat::rate(data.disk_read_rate, true, false),
                TelemetryFormat::rate(data.disk_write_rate, true, false)
            ),
        }
    }

    #[component]
    #[rustfmt::skip]
    fn legend(&mut self, ui: &mut Ui, data: &ResourceSnapshot, palette: Palette, per_row: usize) {
        let mut hovered = None;

        column().width_full().gap(3.).show(ui, |ui| {
            for (i, cores) in data.cpu_cores_percent.chunks(per_row).enumerate() {
                row().key(i).height(21.).gap(6.).show(ui, |ui| {
                    for (j, value) in cores.iter().enumerate() {
                        let n = i * per_row + j;

                        row().key(n).track_hover().size(130., 21.).padding_x(4.).gap(6.)
                            .align(Align::Center).show(ui, |ui| {
                                if ui.hover_within() {
                                    hovered = Some(n);
                                }

                                column().size(21., 13.).radius(1.).background(palette.color(Palette::cpu(n)))
                                    .show(ui, |_| {});
                                Controls::label(&format!("CPU{}", n + 1)).color(palette.color("ink-body")).show(ui);
                                spacer().show(ui);
                                Controls::label(&format!("{value:.1}%")).show(ui);
                            });
                    }
                });
            }
        });

        if self.highlighted != hovered {
            self.highlighted = hovered;
            ui.request_rebuild();
        }
    }

    #[component]
    #[rustfmt::skip]
    fn memory(ui: &mut Ui, data: &ResourceSnapshot, palette: Palette) {
        let mem = data.memory;
        let items = [
            (
                "内存",
                "chart-mem",
                mem.used_bytes,
                mem.total_bytes,
                mem.used_percent(),
            ),
            (
                "交换空间",
                "chart-swap",
                mem.swap_used_bytes,
                mem.swap_total_bytes,
                mem.swap_percent(),
            ),
        ];
        let bytes = |x| TelemetryFormat::bytes(x, true);

        row().width_full().height(57.).padding_left(8.).gap(24.).show(ui, |ui| {
            for (i, (label, token, used, total, percent)) in items.into_iter().enumerate() {
                row().key(i).width(0.).grow(1.).height_full().align(Align::Center).gap(12.).show(ui, |ui| {
                    // Keep the stroke's conservative damage bounds inside its own gauge.
                    column().size(44., 44.).clip(true).show(ui, |ui| {
                        progress_ring_sized(ui, (percent / 100.) as f32, 44., 10., palette.color(token),
                            palette.color("bar-track"));
                    });
                    column().height_full().gap(1.).show(ui, |ui| {
                        Controls::label(label).font_size(Palette::TITLE).weight(600).show(ui);
                        Controls::label(&format!(
                            "{} ({percent:.1}%)，共 {}",
                            bytes(used),
                            bytes(total)
                        )).show(ui);

                        if i == 0 {
                            Controls::label(&format!("缓存 {}", bytes(mem.cached_bytes))).color(Color::Muted)
                                .show(ui);
                        }
                    });
                });
            }
        });
    }

    #[component]
    #[rustfmt::skip]
    fn network(ui: &mut Ui, data: &ResourceSnapshot, prefs: &Settings) {
        let items = [
            (
                "chart-net-rx",
                icons::ARROW_DOWN,
                "接收",
                data.net_rx_rate,
                data.net_rx_total,
            ),
            (
                "chart-net-tx",
                icons::ARROW_UP,
                "发送",
                data.net_tx_rate,
                data.net_tx_total,
            ),
        ];

        row().width_full().height(41.).padding_left(8.).gap(24.).show(ui, |ui| {
            for (token, icon, action, rate, total) in items {
                let color = prefs.palette.color(token);

                row().key(token).width(0.).grow(1.).height_full().align(Align::Center).gap(12.).show(ui, |ui| {
                    row().size(34., 34.).radius(17.).background(color.with_alpha(0.14)).center().show(ui, |ui| {
                        svg(&icon).size(18., 18.).color(color).show(ui);
                    });
                    column().gap(2.).show(ui, |ui| {
                        for (label, value) in [
                            (
                                "正在",
                                TelemetryFormat::rate(rate, true, prefs.network_bits),
                            ),
                            ("总计已", TelemetryFormat::bytes(total, true)),
                        ] {
                            row().key(label).height(18.).gap(12.).align(Align::Center).show(ui, |ui| {
                                Controls::label(&format!("{label}{action}")).color(Color::Muted).show(ui);
                                Controls::label(&value).show(ui);
                            });
                        }
                    });
                });
            }
        });
    }

    #[component]
    #[rustfmt::skip]
    fn disk(ui: &mut Ui, data: &ResourceSnapshot, palette: Palette) {
        row().width_full().height(18.).gap(24.).align(Align::Center).show(ui, |ui| {
            for (label, token, rate, total) in [
                (
                    "读取",
                    "chart-disk-read",
                    data.disk_read_rate,
                    data.disk_read_total,
                ),
                (
                    "写入",
                    "chart-disk-write",
                    data.disk_write_rate,
                    data.disk_write_total,
                ),
            ] {
                row().key(token).align(Align::Center).gap(8.).show(ui, |ui| {
                    column().size(12., 12.).radius(2.).background(palette.color(token)).show(ui, |_| {});
                    Controls::label(&format!(
                        "{label} {}  ·  总计 {}",
                        TelemetryFormat::rate(rate, true, false),
                        TelemetryFormat::bytes(total, true)
                    )).show(ui);
                });
            }
        });
    }
}
