//! /proc and mount probing stay off the UI thread. A busy sampler never queues old ticks.
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread;
use std::time::Duration;

use monitor_sys::{
    FilesystemEntry, ProcessEntry, ProcessSampler, ResourceSampler, ResourceSnapshot, SystemClock,
};
use plico_tree::{RebuildHandle, Ui};

use crate::{Page, Settings};

#[derive(Default)]
pub struct Data {
    pub resources: ResourceSnapshot,
    pub processes: Vec<ProcessEntry>,
    pub mounts: Vec<FilesystemEntry>,
}

struct Sample {
    points: Option<usize>,
    processes: Option<bool>,
    mounts: Option<bool>,
}

enum Update {
    Resources(Box<ResourceSnapshot>),
    Processes(Vec<ProcessEntry>),
    Filesystems(Vec<FilesystemEntry>),
}

pub struct Sampler {
    requests: SyncSender<Sample>,
    results: Receiver<Update>,
    deadlines: [Duration; 3],
    last_page: Page,
}

impl Sampler {
    pub fn start(wake: RebuildHandle) -> Self {
        let (requests, work) = mpsc::sync_channel::<Sample>(1);
        let (tx, results) = mpsc::channel();

        thread::spawn(move || {
            let mut resources = ResourceSampler::default();
            let mut processes = ProcessSampler::default();
            let cores = SystemClock::online_core_count();
            let publish = |value| {
                if tx.send(value).is_ok() {
                    wake.request();
                }
            };

            for job in work {
                if let Some(points) = job.points {
                    resources.set_history_points(points);

                    if let Some(snap) = resources.sample_resources() {
                        publish(Update::Resources(Box::new(snap)));
                    }
                }

                if let Some(divide) = job.processes {
                    publish(Update::Processes(processes.sample_processes(divide, cores)));
                }

                if let Some(all) = job.mounts {
                    publish(Update::Filesystems(FilesystemEntry::collect(all)));
                }
            }
        });

        Self {
            requests,
            results,
            deadlines: [Duration::ZERO; 3],
            last_page: Page::Resources,
        }
    }

    pub fn poll(
        &mut self,
        ui: &mut Ui,
        data: &mut Data,
        page: Page,
        prefs: &Settings,
        refresh: bool,
    ) {
        for msg in self.results.try_iter() {
            match msg {
                Update::Resources(snap) => data.resources = *snap,

                Update::Processes(rows) => data.processes = rows,

                Update::Filesystems(rows) => data.mounts = rows,
            }
        }

        if ui.window_occluded() {
            return;
        }

        if refresh {
            self.deadlines.fill(Duration::ZERO);
        } else if self.last_page != page {
            match page {
                Page::Processes => self.deadlines[1] = Duration::ZERO,

                Page::Filesystems => self.deadlines[2] = Duration::ZERO,

                Page::Resources => {}
            }
        }

        self.last_page = page;
        let now = ui.now();
        let [sample, processes, files] = self.deadlines.map(|at| now >= at);
        let mounts = files && page == Page::Filesystems;

        if sample || processes || mounts {
            let job = Sample {
                points: sample.then_some(prefs.points),
                processes: processes.then_some(prefs.divide_cpu),
                mounts: mounts.then_some(prefs.all_mounts),
            };

            if self.requests.try_send(job).is_err() {
                ui.request_rebuild_at(now + Duration::from_millis(40));
                return;
            }

            if sample {
                self.deadlines[0] = now + prefs.period();
            }

            if processes {
                self.deadlines[1] =
                    now + Duration::from_secs(if page == Page::Processes { 3 } else { 6 });
            }

            if mounts {
                self.deadlines[2] = now + Duration::from_secs(5);
            }
        }

        let mut next = self.deadlines[0].min(self.deadlines[1]);

        if page == Page::Filesystems {
            next = next.min(self.deadlines[2]);
        }

        ui.request_rebuild_at(next);
    }
}
