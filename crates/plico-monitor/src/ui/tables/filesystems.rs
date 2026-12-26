use monitor_sys::{FilesystemEntry, FsSortKey as Field, TelemetryFormat};
use plico_tree::prelude::*;

use super::{Column, Controls, FOOTER, HEADER, ROW, Tables, icons};
use crate::telemetry::Data;

impl Tables {
    #[component]
    #[rustfmt::skip]
    pub fn filesystems(
        &mut self,
        ui: &mut Ui,
        data: &Data,
        [width, height]: [f32; 2],
        refresh: &mut bool,
    ) {
        let columns = Column::layout(
            width,
            &[
                (Field::Device, "设备", 155., 0.),
                (Field::Directory, "目录", 170., 0.),
                (Field::Type, "类型", 84., 0.),
                (Field::Total, "总计", 99., 0.),
                (Field::Free, "空闲", 99., 985.),
                (Field::Available, "可用", 99., 0.),
                (Field::Used, "已用", 99., 0.),
                (Field::Percent, "使用率", 180., 0.),
            ],
        );

        column().size(width, height).background(Color::Panel).show(ui, |ui| {
            self.files.header(ui, &columns);

            let order = self.files;
            let mut rows = data.mounts.iter().collect::<Vec<_>>();

            rows.sort_by(|a, b| order.order(a.compare_by(b, order.key)));

            let space = height - HEADER - FOOTER;

            if rows.is_empty() {
                column().height(space).width_full().center().show(ui, |ui| {
                    Controls::label("暂无挂载信息").color(Color::Muted).show(ui);
                });
            } else {
                each(&rows).key(|f| &f.mount_point).height(space).item_height(ROW).show(ui, |ui, m| {
                    Self::mount(ui, &columns, m);
                });
            }

            row().width_full().height(FOOTER).padding_x(14.).align(Align::Center).gap(8.)
                .background(Color::Surface).show(ui, |ui| {
                    Controls::label(&format!("{} 个文件系统", rows.len())).color(Color::Muted).show(ui);
                    spacer().show(ui);

                    if Controls::tool(ui, "刷新", &icons::REFRESH_CW) {
                        *refresh = true;
                        ui.request_rebuild();
                    }
                });
        });
    }

    #[component]
    #[rustfmt::skip]
    fn mount(ui: &mut Ui, columns: &[Column<Field>], item: &FilesystemEntry) {
        let size = |n| TelemetryFormat::bytes(n, true);

        row().height(ROW).width_full().padding_x(6.).align(Align::Center).show(ui, |ui| {
            for col in columns {
                let value = match col.key {
                    Field::Device => item.device.clone(),

                    Field::Directory => item.mount_point.display().to_string(),

                    Field::Type => item.fs_type.clone(),

                    Field::Total => size(item.total_bytes),

                    Field::Free => size(item.free_bytes),

                    Field::Available => size(item.available_bytes),

                    Field::Used => size(item.used_bytes),

                    Field::Percent => {
                        let pct = item.used_percent();

                        row().width(col.width).padding_x(8.).gap(8.).align(Align::Center).show(ui, |ui| {
                            column().grow(1.).show(ui, |ui| {
                                progress_bar(ui, "使用率", pct as f32 / 100., ProgressOptions::default());
                            });
                            Controls::label(&format!("{pct:.1}%")).show(ui);
                        });
                        continue;
                    }
                };

                col.cell(ui, &value);
            }
        });
    }
}
