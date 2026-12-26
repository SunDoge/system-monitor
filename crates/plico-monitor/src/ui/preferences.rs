use plico_tree::prelude::*;

use super::controls::Controls;
use super::icons;
use super::palette::Palette;
use crate::Monitor;

impl Monitor {
    #[component]
    #[rustfmt::skip]
    fn setting(ui: &mut Ui, label: &str, enabled: &mut bool) -> bool {
        row().width_full().height(30.).align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
            Controls::label(label).show(ui);
            switch(label, enabled).indicator_only().show(ui).changed()
        }).inner
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn preferences(&mut self, ui: &mut Ui) {
        let p = &mut self.prefs;
        let response = modal("首选项", self.settings_open).width(420.).padding(20.).gap(8.).show(ui, |ui| {
            let mut changed = false;

            row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
                svg(&icons::SETTINGS).size(18., 18.).color(Color::Accent).show(ui);
                Controls::label("首选项").font_size(16.).weight(650).show(ui);
                spacer().show(ui);

                let (next, label, icon) = match p.palette {
                    Palette::Dark => (Palette::Light, "切换到浅色", &icons::SUN),

                    Palette::Light => (Palette::Dark, "切换到深色", &icons::MOON),
                };

                if Controls::tool(ui, label, icon) {
                    p.palette = next;
                    changed = true;
                }
            });

            let periods = [(1, "1 秒"), (2, "2 秒"), (3, "3 秒"), (5, "5 秒")]
                .map(|(n, label)| SelectOption::new(n, n, label));

            let points = [
                (30, "30 个点"),
                (60, "60 个点"),
                (120, "120 个点"),
                (300, "300 个点"),
            ].map(|(n, label)| SelectOption::new(n, n, label));

            row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
                Controls::label("资源刷新间隔").show(ui);
                changed |= select("资源刷新间隔", &mut p.seconds, &periods).width(148.).show(ui);
            });
            row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
                Controls::label("历史长度").show(ui);
                changed |= select("历史长度", &mut p.points, &points).width(148.).show(ui);
            });

            changed |= Self::setting(ui, "平滑曲线", &mut p.smooth);
            changed |= Self::setting(ui, "堆叠 CPU 图表", &mut p.stacked);
            changed |= Self::setting(ui, "内存图表使用对数刻度", &mut p.log_memory);
            changed |= Self::setting(ui, "以比特每秒显示网络速率", &mut p.network_bits);
            changed |= Self::setting(ui, "进程 CPU 百分比除以核心数", &mut p.divide_cpu);
            changed |= Self::setting(ui, "显示所有文件系统", &mut p.all_mounts);

            if changed {
                self.refresh = true;
                ui.request_rebuild();
            }

            row().width_full().justify(Justify::End).show(ui, |ui| button("完成").show(ui).clicked()).inner
        });

        if response.dismissed() || response.inner == Some(true) {
            self.settings_open = false;
            ui.request_rebuild();
        }
    }
}
