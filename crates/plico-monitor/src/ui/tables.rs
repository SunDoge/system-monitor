mod filesystems;
mod processes;

use std::cmp::Ordering;

use monitor_sys::{
    FsSortKey, ProcessFilter, ProcessIdentity, ProcessSortKey, SystemClock, TableSortKey,
};
use plico_tree::prelude::*;

use super::controls::Controls;
use super::icons;

const HEADER: f32 = 34.;
const FOOTER: f32 = 48.;
const ROW: f32 = 32.;

#[derive(Clone, Copy)]
struct Sort<K> {
    key: K,
    ascending: bool,
}

impl<K: TableSortKey> Sort<K> {
    fn new(key: K) -> Self {
        Self {
            key,
            ascending: key.default_ascending(),
        }
    }

    fn order(self, result: Ordering) -> Ordering {
        if self.ascending {
            result
        } else {
            result.reverse()
        }
    }

    fn toggle(&mut self, key: K) {
        if key == self.key {
            self.ascending = !self.ascending;
        } else {
            *self = Self::new(key);
        }
    }

    #[component]
    #[rustfmt::skip]
    fn header(&mut self, ui: &mut Ui, columns: &[Column<K>]) {
        row().width_full().height(HEADER).shrink(0.).background(Color::Surface).padding_x(6.)
            .align(Align::Center).show(ui, |ui| {
                for col in columns {
                    let active = self.key == col.key;
                    let clicked = Controls::action(col.label).key(col.key.as_key()).width(col.width).height(28.)
                        .padding_x(8.).gap(4.).show_children(ui, |ui| {
                            Controls::label(col.label).weight(600)
                                .color(if active { Color::Foreground } else { Color::Muted }).show(ui);

                            if active {
                                let icon = if self.ascending { &icons::CHEVRON_UP } else { &icons::CHEVRON_DOWN };

                                svg(icon).size(13., 13.).color(Color::Accent).show(ui);
                            }
                        }).response.clicked();

                    if clicked {
                        self.toggle(col.key);
                        ui.request_rebuild();
                    }
                }
            });
    }
}

struct Column<K> {
    key: K,
    label: &'static str,
    width: f32,
}

impl<K: TableSortKey> Column<K> {
    fn layout(width: f32, spec: &[(K, &'static str, f32, f32)]) -> Vec<Self> {
        let visible = spec.iter().filter(|(_, _, _, min)| width >= *min);
        let total = visible.clone().map(|(_, _, w, _)| w).sum::<f32>();
        let scale = (width - 22.) / total;

        visible
            .map(|&(key, label, weight, _)| Self {
                key,
                label,
                width: (weight * scale).floor(),
            })
            .collect()
    }

    #[component]
    fn cell(&self, ui: &mut Ui, label: &str) {
        row()
            .key(self.key.as_key())
            .width(self.width)
            .height(ROW)
            .padding_x(8.)
            .align(Align::Center)
            .show(ui, |ui| {
                Controls::label(label).ellipsis(true).show(ui);
            });
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Dialog {
    Details,
    End,
}

pub struct Tables {
    uid: u32,
    filter: ProcessFilter,
    query: String,
    search: bool,
    focus_search: bool,
    selected: Option<ProcessIdentity>,
    dialog: Option<Dialog>,
    error: Option<String>,

    processes: Sort<ProcessSortKey>,
    files: Sort<FsSortKey>,
}

impl Default for Tables {
    fn default() -> Self {
        Self {
            uid: SystemClock::current_uid(),
            filter: ProcessFilter::Mine,
            query: String::new(),
            search: false,
            focus_search: false,
            selected: None,
            dialog: None,
            error: None,

            processes: Sort::new(ProcessSortKey::Cpu),
            files: Sort::new(FsSortKey::Directory),
        }
    }
}
