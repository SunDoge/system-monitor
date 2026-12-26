use std::mem;

use monitor_sys::{
    ProcessEntry, ProcessFilter, ProcessSignal, ProcessSortKey as Field, TelemetryFormat,
};
use plico_tree::prelude::*;

use super::{Column, Controls, Dialog, FOOTER, HEADER, ROW, Tables, icons};
use crate::telemetry::Data;

impl Tables {
    pub fn toggle_search(&mut self) {
        self.search = !self.search;
        self.focus_search = self.search;

        if !self.search {
            self.query.clear();
        }
    }

    pub fn escape(&mut self) -> bool {
        if self.dialog.take().is_some() {
            return true;
        }

        if self.search {
            self.toggle_search();
            return true;
        }

        self.selected.take().is_some()
    }

    #[component]
    #[rustfmt::skip]
    pub fn processes(
        &mut self,
        ui: &mut Ui,
        data: &Data,
        [width, height]: [f32; 2],
        refresh: &mut bool,
    ) {
        let columns = Column::layout(
            width,
            &[
                (Field::Name, "名称", 245., 0.),
                (Field::Cpu, "% CPU", 95., 0.),
                (Field::Pid, "ID", 86., 0.),
                (Field::Memory, "内存", 110., 0.),
                (Field::VirtualMemory, "虚拟内存", 110., 1050.),
                (Field::ResidentMemory, "常驻内存", 110., 1170.),
                (Field::SharedMemory, "共享内存", 110., 1170.),
                (Field::DiskReadRate, "磁盘读取", 132., 0.),
                (Field::DiskWriteRate, "磁盘写入", 132., 0.),
            ],
        );

        let search_height = if self.search { 46. } else { 0. };
        let space = height - HEADER - FOOTER - search_height;

        column().size(width, height).background(Color::Panel).show(ui, |ui| {
            if self.search {
                row().height(search_height).shrink(0.).width_full().center().gap(8.).show(ui, |ui| {
                    let (id, edit) = text_input("搜索进程", &mut self.query).placeholder("按进程名、PID、用户或命令行搜索…")
                        .width(360.).show_id(ui);

                    if mem::take(&mut self.focus_search) {
                        ui.request_focus(id);
                    }

                    if Controls::tool(ui, "关闭搜索", &icons::X) {
                        self.toggle_search();
                        ui.request_rebuild();
                    } else if edit.changed() {
                        ui.request_rebuild();
                    }
                });
            }

            self.processes.header(ui, &columns);

            let query = self.query.trim().to_lowercase();
            let order = self.processes;
            let mut rows = data.processes.iter().filter(|p| p.matches_filter(self.filter, self.uid, &query))
                .collect::<Vec<_>>();

            rows.sort_unstable_by(|a, b| {
                order.order(a.compare_by(b, order.key)).then_with(|| a.pid.cmp(&b.pid))
            });

            if rows.is_empty() {
                column().height(space).width_full().center().show(ui, |ui| {
                    Controls::label("没有匹配的进程").color(Color::Muted).show(ui);
                });
            } else {
                each(&rows).key(|p| p.identity()).height(space).item_height(ROW).show(ui, |ui, p| {
                    let active = self.selected == Some(p.identity());
                    let mut line = Controls::action(&p.name).width_full().height(ROW).padding_x(6.)
                        .toggle_state(active);

                    if active {
                        line = line.background(Color::Selection);
                    }

                    let clicked = line.show_children(ui, |ui| {
                        for col in &columns {
                            col.cell(ui, &Self::value(p, col.key));
                        }
                    }).response.clicked();

                    if clicked {
                        self.selected = Some(p.identity());
                        ui.request_rebuild();
                    }
                });
            }

            let selected = self.selected.and_then(|id| rows.iter().copied().find(|p| p.identity() == id));

            if selected.is_none() {
                self.selected = None;
                self.dialog = None;
            }

            self.actions(ui, rows.len(), selected, refresh);
        });

        // Resolve by PID *and* start time after every sample, including while the dialog is open.
        let selected = self.selected.and_then(|id| data.processes.iter().find(|p| p.identity() == id));

        self.dialog(ui, selected, refresh);
    }

    fn value(p: &ProcessEntry, key: Field) -> String {
        let bytes = |n| TelemetryFormat::bytes(n, true);
        let rate = |n: Option<f64>| {
            n.map(|v| TelemetryFormat::rate(v, true, false))
                .unwrap_or_else(|| "—".into())
        };

        match key {
            Field::Name => p.name.clone(),

            Field::Cpu => format!("{:.1}", p.cpu_percent),

            Field::Pid => p.pid.to_string(),

            Field::User => p.user.clone(),

            Field::State => p.state.label().into(),

            Field::Memory => bytes(p.memory_bytes),

            Field::VirtualMemory => bytes(p.virtual_bytes),

            Field::ResidentMemory => bytes(p.resident_bytes),

            Field::SharedMemory => bytes(p.shared_bytes),

            Field::DiskReadTotal => p.disk_read_total.map(bytes).unwrap_or_else(|| "—".into()),

            Field::DiskWriteTotal => p.disk_write_total.map(bytes).unwrap_or_else(|| "—".into()),

            Field::DiskReadRate => rate(p.disk_read_rate),

            Field::DiskWriteRate => rate(p.disk_write_rate),

            Field::Priority => p.priority_description(),
        }
    }

    #[component]
    #[rustfmt::skip]
    fn actions(
        &mut self,
        ui: &mut Ui,
        count: usize,
        selected: Option<&ProcessEntry>,
        refresh: &mut bool,
    ) {
        let options = [
            ProcessFilter::Mine,
            ProcessFilter::Active,
            ProcessFilter::All,
        ].map(|filter| SelectOption::new(filter, filter, filter.label()));

        row().width_full().height(FOOTER).padding_x(12.).align(Align::Center).gap(10.)
            .background(Color::Surface).show(ui, |ui| {
                if select("进程范围", &mut self.filter, &options).width(142.).show(ui) {
                    ui.request_rebuild();
                }

                Controls::label(&format!("{count} 个进程")).color(Color::Muted).show(ui);
                spacer().show(ui);

                if Controls::tool(ui, "刷新", &icons::REFRESH_CW) {
                    *refresh = true;
                    ui.request_rebuild();
                }

                for (i, (dialog, icon, label)) in [
                    (Dialog::Details, &icons::INFO, "属性"),
                    (Dialog::End, &icons::CIRCLE_STOP, "结束进程…"),
                ].iter().enumerate()
                {
                    let disabled = selected.is_none_or(|p| *dialog == Dialog::End && p.pid <= 1);
                    let clicked = Controls::action(label).key(i).padding_x(10.).height(30.).gap(6.).disabled(disabled)
                        .background(Color::Control).show_children(ui, |ui| {
                            svg(icon).size(14., 14.).color(Color::Muted).show(ui);
                            Controls::label(label).show(ui);
                        }).response.clicked();

                    if clicked {
                        self.dialog = Some(*dialog);
                        ui.request_rebuild();
                    }
                }
            });
    }

    #[component]
    #[rustfmt::skip]
    fn dialog(&mut self, ui: &mut Ui, selected: Option<&ProcessEntry>, refresh: &mut bool) {
        let end = self.dialog == Some(Dialog::End);
        let title = if end { "结束进程" } else { "进程属性" };
        let result = modal(title, self.dialog.is_some()).width(430.).show(ui, |ui| {
            let Some(p) = selected else { return };

            Controls::label(&format!("{}  ·  {}", p.name, p.pid)).weight(650).font_size(16.).ellipsis(true)
                .show(ui);

            if end {
                Controls::label("此操作会发送 SIGTERM，未保存的更改可能丢失。").show(ui);
            } else {
                for (label, key) in [
                    ("用户", Field::User),
                    ("状态", Field::State),
                    ("内存", Field::Memory),
                    ("磁盘读取总计", Field::DiskReadTotal),
                    ("磁盘写入总计", Field::DiskWriteTotal),
                    ("优先级", Field::Priority),
                ] {
                    row().key(key).width_full().justify(Justify::SpaceBetween).show(ui, |ui| {
                        Controls::label(label).color(Color::Muted).show(ui);
                        Controls::label(&Self::value(p, key)).show(ui);
                    });
                }
                Controls::label(&p.cmdline).ellipsis(true).color(Color::Muted).show(ui);
            }

            row().width_full().justify(Justify::End).gap(8.).show(ui, |ui| {
                if button(if end { "取消" } else { "关闭" }).show(ui).clicked() {
                    self.dialog = None;
                    ui.request_rebuild();
                }

                if end && button("结束进程").disabled(p.pid <= 1).show(ui).clicked() {
                    self.error = p.identity().send_signal(ProcessSignal::Term).err();
                    *refresh = true;
                    self.dialog = None;
                    ui.request_rebuild();
                }
            });
        });

        if result.dismissed() {
            self.dialog = None;
            ui.request_rebuild();
        }

        let notice = modal("操作失败", self.error.is_some()).width(400.).show(ui, |ui| {
            Controls::label(self.error.as_deref().unwrap_or_default()).show(ui);
            button("关闭").show(ui).clicked()
        });

        if notice.dismissed() || notice.inner == Some(true) {
            self.error = None;
            ui.request_rebuild();
        }
    }
}
