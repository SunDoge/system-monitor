use plico_desktop::EffectPayload;
use plico_tree::prelude::*;

use super::controls::Controls;
use super::icons;
use super::palette::Palette;
use crate::{Monitor, Page};

impl Monitor {
    #[component]
    #[rustfmt::skip]
    pub(crate) fn shell(&mut self, ui: &mut Ui) {
        let [width, height] = ui.viewport_size();
        let palette = self.prefs.palette;
        let border = if ui.window_maximized() || ui.window_fullscreen() { 0. } else { 1. };
        let radius = if border > 0. { Palette::RADIUS } else { 0. };

        column().size_full().background(Color::Surface).radius(radius)
            .border(border, palette.color("border-strong")).show(ui, |ui| {
                self.title_bar(ui, radius);
                self.toolbar(ui);

                let size = [width - 2. * border, height - 2. * border - 80.];

                match self.page {
                    Page::Resources => {
                        self.dashboard.show(ui, &self.data.resources, &self.prefs, size)
                    }

                    Page::Processes => {
                        self.tables.processes(ui, &self.data, size, &mut self.refresh)
                    }

                    Page::Filesystems => {
                        self.tables.filesystems(ui, &self.data, size, &mut self.refresh)
                    }
                }
            });

        self.preferences(ui);
    }

    #[component]
    #[rustfmt::skip]
    fn title_bar(&mut self, ui: &mut Ui, radius: f32) {
        let bar = plico_ui::header_bar().zoom(36. / 34.).labels("最小化", "最大化或还原", "关闭");
        let [left, right] = bar.control_insets(ui);
        let palette = self.prefs.palette;

        column().width_full().height(34.).shrink(0.).background(palette.color("titlebar"))
            .radius(radius).show(ui, |ui| {
                let command = bar.show(ui, |ui| {
                    row().width_full().height(34.).show(ui, |ui| {
                        if let Some(command) =
                            plico_ui::window_drag_region(ui, "移动窗口", |ui| {
                                row().grow(1.).height_full().padding_left((right - left).max(0.))
                                    .padding_right((left - right).max(0.)).center().show(ui, |ui| {
                                        Controls::label("系统监视器").weight(600).font_size(Palette::TITLE)
                                            .color(palette.color("titlebar-foreground")).show(ui);
                                    });
                            })
                        {
                            self.effects.push(EffectPayload::window(command));
                        }
                    });
                });

                if let Some(command) = command {
                    self.effects.push(EffectPayload::window(command));
                }
            });
    }

    #[component]
    #[rustfmt::skip]
    fn toolbar(&mut self, ui: &mut Ui) {
        let palette = self.prefs.palette;
        let actions = [
            (Page::Resources, "资源(R)", icons::ACTIVITY, 86.),
            (Page::Processes, "进程(P)", icons::CPU, 86.),
            (Page::Filesystems, "文件系统(F)", icons::HARD_DRIVE, 116.),
        ];

        row().width_full().height(46.).shrink(0.).padding_x(12.).align(Align::Center)
            .background(palette.color("sidebar")).justify(Justify::SpaceBetween).show(ui, |ui| {
                row().width(120.).gap(4.).show(ui, |ui| {
                    if self.page == Page::Processes && Controls::tool(ui, "搜索", &icons::SEARCH) {
                        self.tables.toggle_search();
                        ui.request_rebuild();
                    }
                });

                row().height(36.).padding_x(4.).gap(4.).align(Align::Center).radius(Palette::RADIUS)
                    .border(1., Color::Border).show(ui, |ui| {
                        for (index, (page, name, icon, width)) in actions.iter().enumerate() {
                            let active = self.page == *page;
                            let mut tab = Controls::action(name).key(index).width(*width).height(27.).gap(6.)
                                .toggle_state(active).justify(Justify::Center);

                            if active {
                                tab = tab.background(Color::Panel).border(1., palette.color("border-strong"));
                            }

                            let response = tab.show_children(ui, |ui| {
                                svg(icon).size(14., 14.).color(if active { Color::Accent } else { Color::Muted })
                                    .show(ui);
                                Controls::label(name).font_size(Palette::TITLE)
                                    .weight(if active { 600 } else { 500 })
                                    .color(if active { Color::Foreground } else { Color::Muted }).show(ui);
                            }).response;

                            if response.clicked() && !active {
                                self.page = *page;
                                ui.request_rebuild();
                            }
                        }
                    });

                row().width(120.).justify(Justify::End).show(ui, |ui| {
                    if Controls::tool(ui, "首选项", &icons::ELLIPSIS_VERTICAL) {
                        self.settings_open = true;
                        ui.request_rebuild();
                    }
                });
            });
    }
}
