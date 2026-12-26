use monitor_sys::{FilesystemEntry, ProcessEntry, ProcessState, SystemClock};
use plico_tree::{Size, TreeTester};

use super::*;

// Exercise the production shell without starting a live /proc worker.
#[derive(Default)]
struct Fixture(Monitor);

impl TreeView for Fixture {
    fn show(&mut self, ui: &mut Ui) {
        self.0.shell(ui);
    }
}

impl Fixture {
    fn process(pid: i32) -> ProcessEntry {
        ProcessEntry {
            pid,
            ppid: 0,
            uid: SystemClock::current_uid(),
            user: "demo".into(),
            name: format!("worker-{pid}"),
            cmdline: format!("--name worker-{pid}"),
            state: ProcessState::Running,
            starttime_ticks: 1,

            cpu_percent: f64::from(pid % 100),
            virtual_bytes: 0,
            resident_bytes: 0,
            shared_bytes: 0,
            memory_bytes: 0,

            disk_read_total: None,
            disk_write_total: None,
            disk_read_rate: None,
            disk_write_rate: None,

            nice: 0,
            threads: 1,
            cpu_time_ticks: 0,
            started_at_unix: 0,
        }
    }

    fn open(self) -> TreeTester<Self> {
        let mut test = TreeTester::with_viewport(self, Size::new(1200., 800.));

        test.set_reduced_motion(true);
        test
    }
}

#[test]
fn search_handles_a_virtualized_process_and_pid_reuse_closes_confirmation() {
    let mut app = Fixture::default();

    app.0.data.processes = (10_000..11_000).map(Fixture::process).collect();

    let mut test = app.open();
    test.click_button("进程(P)");
    assert!(test.has_text("worker-10099"));
    assert!(!test.has_text("worker-10001"));

    test.click_button("搜索");
    test.type_text("10001");
    assert!(test.has_text("worker-10001"));
    assert!(!test.has_text("worker-10099"));

    test.click_button("worker-10001");
    test.click_button("结束进程…");
    assert!(test.has_text("取消"));

    // Replace the process while the dialog is open. No signal is sent in this test.
    test.source
        .update(|fixture| fixture.0.data.processes[1].starttime_ticks = 2);
    test.frame();
    assert!(!test.has_text("取消"));
}

#[test]
fn mount_sort_uses_values_instead_of_formatted_strings() {
    let mut app = Fixture::default();

    for (device, mount, size) in [("small", "/a", 999), ("large", "/b", 1024 * 1024)] {
        app.0.data.mounts.push(FilesystemEntry {
            device: device.into(),
            mount_point: mount.into(),
            fs_type: "ext4".into(),
            total_bytes: size,
            free_bytes: 0,
            available_bytes: 0,
            used_bytes: size,
            is_pseudo: false,
        });
    }

    let mut test = app.open();
    test.click_button("文件系统(F)");
    assert!(test.text_bounds("small").unwrap().y0 < test.text_bounds("large").unwrap().y0);

    test.click_button("总计");
    assert!(test.text_bounds("small").unwrap().y0 > test.text_bounds("large").unwrap().y0);
}

#[test]
fn chart_options_and_collapse_survive_navigation() {
    let mut test = Fixture::default().open();
    test.click_button("首选项");
    test.click_toggle("堆叠 CPU 图表");
    test.click_button("完成");

    let prefs = &test.view().0.prefs;
    assert!(prefs.stacked && prefs.smooth && !prefs.log_memory);

    assert!(test.text_bounds("CPU1").is_some());
    test.click_button("CPU");
    assert!(test.text_bounds("CPU1").is_none());

    test.click_button("进程(P)");
    test.click_button("资源(R)");
    test.resize(840, 560);
    assert!(test.text_bounds("CPU1").is_none());

    test.click_button("CPU");
    assert!(test.text_bounds("CPU1").is_some());
}
