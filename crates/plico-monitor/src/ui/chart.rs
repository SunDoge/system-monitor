//! One immutable image per sample and plot. Only LivePose changes between ticks.
mod raster;

use std::time::Duration;

use monitor_sys::{ResourcePoint, ResourceSnapshot, TelemetryFormat};
use plico::Bitmap;
use plico_tree::NodeId;
use plico_tree::prelude::*;

use super::controls::Controls;
use super::motion::Motion;
use super::palette::Palette;
use crate::Settings;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Metric {
    Cpu,
    Memory,
    Network,
    Disk,
}

impl Metric {
    pub const ALL: [Self; 4] = [Self::Cpu, Self::Memory, Self::Network, Self::Disk];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",

            Self::Memory => "内存和交换空间",

            Self::Network => "网络",

            Self::Disk => "磁盘",
        }
    }

    fn gutter(self) -> f32 {
        match self {
            Self::Cpu | Self::Memory => 48.,

            Self::Network | Self::Disk => 92.,
        }
    }

    fn pair(self, p: &ResourcePoint) -> [f64; 2] {
        match self {
            Self::Memory => [p.mem_percent, p.swap_percent],

            Self::Network => [p.net_rx_bytes_per_sec, p.net_tx_bytes_per_sec],

            Self::Disk => [p.disk_read_bytes_per_sec, p.disk_write_bytes_per_sec],

            Self::Cpu => unreachable!("CPU has a series for each core"),
        }
    }

    fn tooltip(self, point: &ResourcePoint, prefs: &Settings) -> String {
        let rate = |n| TelemetryFormat::rate(n, true, self == Self::Network && prefs.network_bits);

        match self {
            Self::Cpu => format!("总计 {:.1}%", point.cpu_total),

            Self::Memory => format!(
                "内存 {:.1}%  ·  交换 {:.1}%",
                point.mem_percent, point.swap_percent
            ),

            Self::Network => format!(
                "接收 {}  ·  发送 {}",
                rate(point.net_rx_bytes_per_sec),
                rate(point.net_tx_bytes_per_sec)
            ),

            Self::Disk => format!(
                "读 {}  ·  写 {}",
                rate(point.disk_read_bytes_per_sec),
                rate(point.disk_write_bytes_per_sec)
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct PlotSpec {
    kind: Metric,
    seq: u64,
    size: [f32; 2],
    palette: Palette,

    period: Duration,
    points: usize,
    smooth: bool,
    reduced: bool,
    log: bool,
    stacked: bool,
    highlight: Option<usize>,
    bits: bool,
}

impl PlotSpec {
    // Leave room for the centered axis labels, but only animate the ink.
    // The widest line is 2.5 DIP, so two pixels contain its antialiasing fringe.
    const INSET: f32 = 8.;
    const BLEED: f32 = 2.;
    const IMAGE_TOP: f32 = Self::INSET - Self::BLEED;

    fn step(self) -> f32 {
        self.size[0] / (self.points - 1) as f32
    }

    fn y(self, ratio: f64) -> f32 {
        self.size[1] - Self::INSET - ratio.clamp(0., 1.) as f32 * (self.size[1] - 2. * Self::INSET)
    }

    fn ratio(self, percent: f64) -> f64 {
        if self.log {
            percent.clamp(0., 100.).ln_1p() / 101_f64.ln()
        } else {
            percent / 100.
        }
    }

    fn ticks(self, peak: f64) -> Vec<(f64, String)> {
        let compact = self.size[1] < 96.;

        match self.kind {
            Metric::Cpu | Metric::Memory => {
                let levels: &[u8] = match (compact, self.log) {
                    (true, true) => &[0, 5, 25, 100],
                    (true, false) => &[0, 50, 100],
                    (false, true) => &[0, 1, 5, 10, 25, 50, 100],
                    (false, false) => &[0, 20, 40, 60, 80, 100],
                };

                levels
                    .iter()
                    .map(|&n| (self.ratio(f64::from(n)), format!("{n} %")))
                    .collect()
            }

            Metric::Disk | Metric::Network => {
                let steps = if compact { 2 } else { 4 };

                (0..=steps)
                    .map(|i| {
                        let ratio = f64::from(i) / f64::from(steps);
                        (ratio, TelemetryFormat::rate(ratio * peak, true, self.bits))
                    })
                    .collect()
            }
        }
    }

    fn tick_label(self, i: u32) -> String {
        let seconds = ((self.points - 1) as f64 * self.period.as_secs_f64() * f64::from(5 - i) / 5.)
            .round() as u32;

        match (seconds / 60, seconds % 60) {
            (0, 0) => "现在".into(),

            (0, s) => format!("{s} 秒"),

            (m, 0) => format!("{m} 分"),

            (m, s) => format!("{m}分{s}秒"),
        }
    }
}

struct Frame {
    spec: PlotSpec,
    ticks: Vec<(f64, String)>,
    image: Bitmap,
}

#[derive(Default)]
pub struct Plot {
    frame: Option<Frame>,
    anchor: Option<NodeId>,
    pose: LivePose,
}

impl Plot {
    #[component]
    #[rustfmt::skip]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        kind: Metric,
        snap: &ResourceSnapshot,
        prefs: &Settings,
        size: [f32; 2],
        highlight: Option<usize>,
    ) {
        let gutter = kind.gutter();
        let width = (size[0] - 8. - gutter).max(1.);
        let height = size[1];
        let spec = PlotSpec {
            kind,
            seq: snap.latest_seq,
            size: [width, height],
            palette: prefs.palette,

            period: prefs.period(),
            points: prefs.points,
            smooth: prefs.smooth,
            reduced: ui.display_preferences().reduce_motion || snap.latest_seq == 0,
            log: kind == Metric::Memory && prefs.log_memory,
            stacked: kind == Metric::Cpu && prefs.stacked,
            highlight: highlight.filter(|_| kind == Metric::Cpu),
            bits: kind == Metric::Network && prefs.network_bits,
        };

        if self.frame.as_ref().is_none_or(|f| f.spec != spec) {
            let new_sample = self.frame.as_ref().is_none_or(|f| f.spec.seq != spec.seq);
            let changed_bounds = self.frame.as_ref().is_some_and(|f| {
                f.spec.size != spec.size
                    || f.spec.points != spec.points
                    || f.spec.reduced != spec.reduced
            });

            if new_sample {
                self.pose = Motion::roll(ui.now(), spec.period, spec.step(), spec.reduced);
            } else if changed_bounds {
                self.pose.x = Animated::new(if spec.reduced { 0. } else { -f64::from(spec.step()) });
            }

            self.frame = Frame::draw(spec, snap);
        }

        let Some(frame) = &self.frame else {
            text("图表暂不可用").show(ui);
            return;
        };

        column().width_full().height(height + 17.).padding_left(8.).shrink(0.).show(ui, |ui| {
            row().width_full().height(height).show(ui, |ui| {
                let (node, _) = column().size(width, height).clip(true).track_hover().group(kind.name())
                    .show_id(ui, |ui| {
                    let [w, h] = frame.image.dimensions();

                    row().size(w as f32, h as f32).absolute(-4., PlotSpec::IMAGE_TOP)
                        .live_pose(self.pose).show(ui, |ui| {
                            bitmap(&frame.image).size_full().fit(ImageFit::FillBox).show(ui);
                        });

                    if let Some(p) = ui.pointer_within()
                        && let Some(rect) = self.anchor.and_then(|id| ui.rect_of(id))
                    {
                        let x = ((p.x - rect.x0) as f32).clamp(0., width);
                        let latest = width
                            + if spec.reduced { 0. } else { spec.step() + self.pose.x.value(ui.now()) as f32 };
                        let offset = ((latest - x) / spec.step()).round() as usize;

                        if let Some(point) = snap.history.iter().rev().nth(offset) {
                            column().absolute(x, 8.).size(1., height - 16.).background(Color::Muted)
                                .show(ui, |_| {});
                            let label = kind.tooltip(point, prefs);
                            let tip_width =
                                (label.chars().count() as f32 * 8. + 42.).min(width);

                            row().absolute((x + 10.).min(width - tip_width), 8.).height(28.).padding_x(8.)
                                .align(Align::Center).background(Color::Control).radius(Palette::CONTROL_RADIUS)
                                .border(1., Color::Border).show(ui, |ui| {
                                    Controls::label(&label).show(ui);
                                });
                        }
                    }
                });
                self.anchor = Some(node);

                column().size(gutter, height).show(ui, |ui| {
                    for (i, (ratio, label)) in frame.ticks.iter().enumerate() {
                        row().key(i).absolute(8., spec.y(*ratio) - 8.).height(16.)
                            .align(Align::Center).show(ui, |ui| {
                                Controls::tick(label).show(ui);
                            });
                    }
                });
            });
            row().width(width).height(17.).align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
                for i in 0..6 {
                    Controls::tick(&spec.tick_label(i)).key(i).show(ui);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use plico_tree::{Size, TreeTester};

    use super::*;

    #[derive(Default)]
    struct Fixture {
        plot: Plot,
        data: ResourceSnapshot,
        settings: Settings,
    }

    impl TreeView for Fixture {
        fn show(&mut self, ui: &mut Ui) {
            let size = ui.viewport_size();

            self.plot
                .show(ui, Metric::Cpu, &self.data, &self.settings, size, None);
        }
    }

    impl Fixture {
        fn image(&self) -> &Bitmap {
            &self.plot.frame.as_ref().unwrap().image
        }
    }

    #[test]
    fn chart_tooltip_tracks_samples_and_disappears_on_exit() {
        let mut fixture = Fixture::default();
        fixture.data.latest_seq = 2;

        for seq in 1..=2 {
            fixture.data.history.push_back(ResourcePoint {
                seq,
                cpu_total: seq as f64 * 10.,
                cpu_cores: vec![seq as f64 * 10.],
                mem_percent: 0.,
                swap_percent: 0.,
                net_rx_bytes_per_sec: 0.,
                net_tx_bytes_per_sec: 0.,
                disk_read_bytes_per_sec: 0.,
                disk_write_bytes_per_sec: 0.,
            });
        }

        let mut test = TreeTester::with_viewport(fixture, Size::new(540., 120.));
        test.set_reduced_motion(true);

        test.move_pointer(491., 60.);
        assert!(test.text_bounds("总计 20.0%").is_some());

        test.move_pointer(483., 60.);
        assert!(test.text_bounds("总计 10.0%").is_some());

        test.move_pointer(528., 60.);
        assert!(test.text_bounds("总计 10.0%").is_none());
    }

    #[test]
    fn scrolling_moves_the_cached_image_until_a_new_sample_or_resize() {
        let mut fixture = Fixture::default();
        fixture.data.latest_seq = 10;

        let mut test = TreeTester::with_viewport(fixture, Size::new(540., 120.));
        let first = test.view().image().pixel_blob().id();
        let half = Duration::from_millis(490);

        test.advance(half);
        test.source.request_rebuild();
        test.frame();

        let pose = &test.view().plot.pose.x;
        assert!(pose.value(half) < 0. && pose.value(half) > pose.target());
        assert_eq!(first, test.view().image().pixel_blob().id());

        test.source.update(|f| f.data.latest_seq += 1);
        test.frame();

        let second = test.view().image().pixel_blob().id();
        assert_ne!(first, second);

        test.resize(640, 120);
        assert_ne!(second, test.view().image().pixel_blob().id());

        test.set_reduced_motion(true);
        assert_eq!(test.view().plot.pose.x.target(), 0.);
    }
}
