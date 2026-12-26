use monitor_sys::ResourceSnapshot;
use plico::Bitmap;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Point, Stroke, Transform};

use super::{Frame, Metric, Palette, PlotSpec};

impl Frame {
    pub(super) fn draw(spec: PlotSpec, data: &ResourceSnapshot) -> Option<Self> {
        let peak = match spec.kind {
            Metric::Cpu | Metric::Memory => 100.,

            Metric::Network | Metric::Disk => {
                data.history
                    .iter()
                    .flat_map(|p| spec.kind.pair(p))
                    .fold(1024_f64, f64::max)
                    * 1.15
            }
        };
        let ticks = spec.ticks(peak);
        let width = (spec.size[0] + spec.step() + 8.).ceil() as u32;
        let height = (spec.size[1] - 2. * PlotSpec::IMAGE_TOP).ceil() as u32;
        let mut surface = Pixmap::new(width, height)?;

        // The plots always lie on an opaque card. Precompose that constant color so
        // tiny-skia premultiplied pixels are also valid straight-alpha bitmap data.
        surface.fill(spec.palette.ink("card", 1.));
        spec.grid(&mut surface, &ticks);

        if data.history.len() >= 2 {
            match spec.kind {
                Metric::Cpu => spec.cores(&mut surface, data),

                kind => {
                    let colors = match kind {
                        Metric::Memory => ["chart-mem", "chart-swap"],

                        Metric::Network => ["chart-net-rx", "chart-net-tx"],

                        Metric::Disk => ["chart-disk-read", "chart-disk-write"],

                        Metric::Cpu => unreachable!(),
                    };

                    for (index, token) in colors.into_iter().enumerate() {
                        let points = data
                            .history
                            .iter()
                            .map(|sample| {
                                let raw = kind.pair(sample)[index];
                                let ratio = if kind == Metric::Memory {
                                    spec.ratio(raw)
                                } else {
                                    raw / peak
                                };

                                Point::from_xy(spec.x(sample.seq as i64), spec.y(ratio))
                            })
                            .collect::<Vec<_>>();
                        let fill = (index == 0 && kind != Metric::Disk).then_some(0.12);

                        spec.series(&mut surface, &points, token, 2., 1., fill);
                    }
                }
            }
        }

        let image = Bitmap::from_rgba(width, height, surface.take()).ok()?;

        Some(Self { spec, image, ticks })
    }
}

impl PlotSpec {
    fn plot_transform() -> Transform {
        Transform::from_translate(0., -Self::IMAGE_TOP)
    }

    fn x(self, seq: i64) -> f32 {
        let right = self.seq as i64 - i64::from(!self.reduced);

        4. + self.size[0] + (seq - right) as f32 * self.step()
    }

    fn grid(self, surface: &mut Pixmap, ticks: &[(f64, String)]) {
        let mut path = PathBuilder::new();
        let width = 4. + self.size[0] + self.step();

        for (ratio, _) in ticks {
            let y = self.y(*ratio);

            path.move_to(4., y);
            path.line_to(width, y);
        }

        let stride = (((self.points - 1) as f64 / 5.).round() as i64).max(2);
        let last = self.seq as i64;
        let first = (last - self.points as i64).div_euclid(stride) * stride;

        for seq in (first..=last + stride).step_by(stride as usize) {
            let x = self.x(seq);
            path.move_to(x, Self::INSET);
            path.line_to(x, self.size[1] - Self::INSET);
        }

        if let Some(path) = path.finish() {
            let mut brush = Paint::default();
            brush.set_color(self.palette.ink("border", 0.65));
            surface.stroke_path(
                &path,
                &brush,
                &Stroke::default(),
                Self::plot_transform(),
                None,
            );
        }
    }

    fn cores(self, surface: &mut Pixmap, data: &ResourceSnapshot) {
        let count = data.core_count.max(1);
        let mut acc = vec![0_f64; data.history.len()];
        let mut series = Vec::with_capacity(count);

        for core in 0..count {
            let points = data
                .history
                .iter()
                .zip(&mut acc)
                .map(|(point, sum)| {
                    let value = point.cpu_cores.get(core).copied().unwrap_or_default();
                    let percent = if self.stacked {
                        *sum += value / count as f64;
                        *sum
                    } else {
                        value
                    };

                    Point::from_xy(self.x(point.seq as i64), self.y(percent / 100.))
                })
                .collect::<Vec<_>>();

            series.push((core, points));
        }

        // Back to front, with the hovered line on top unless areas must stay stacked.
        series.reverse();

        if let Some(core) = self.highlight
            && !self.stacked
            && core < count
        {
            let selected = series.remove(count - core - 1);
            series.push(selected);
        }

        for (core, points) in series {
            let selected = self.highlight == Some(core);
            let alpha = if self.highlight.is_some() && !selected {
                0.2
            } else {
                1.
            };
            let width = if selected { 2.5 } else { 1.5 };

            self.series(
                surface,
                &points,
                Palette::cpu(core),
                width,
                alpha,
                self.stacked.then_some(0.32 * alpha),
            );
        }
    }

    fn series(
        self,
        surface: &mut Pixmap,
        points: &[Point],
        token: &str,
        width: f32,
        alpha: f32,
        fill: Option<f32>,
    ) {
        let mut builder = PathBuilder::new();
        builder.move_to(points[0].x, points[0].y);

        for (i, pair) in points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);

            if self.smooth {
                let prev = points[i.saturating_sub(1)];
                let next = points[(i + 2).min(points.len() - 1)];
                let dx = (b.x - a.x) / 3.;
                let y1 = (a.y + (b.y - prev.y) / 6.).clamp(Self::INSET, self.size[1] - Self::INSET);
                let y2 = (b.y - (next.y - a.y) / 6.).clamp(Self::INSET, self.size[1] - Self::INSET);

                builder.cubic_to(a.x + dx, y1, b.x - dx, y2, b.x, b.y);
            } else {
                builder.line_to(b.x, b.y);
            }
        }

        let mut brush = Paint::default();

        if let Some(opacity) = fill
            && points.iter().any(|p| p.y < self.size[1] - Self::INSET)
        {
            let mut area = builder.clone();
            area.line_to(points[points.len() - 1].x, self.size[1] - Self::INSET);
            area.line_to(points[0].x, self.size[1] - Self::INSET);
            area.close();

            if let Some(shape) = area.finish() {
                brush.set_color(self.palette.ink(token, opacity));
                surface.fill_path(
                    &shape,
                    &brush,
                    FillRule::Winding,
                    Self::plot_transform(),
                    None,
                );
            }
        }

        let Some(path) = builder.finish() else { return };
        let stroke = Stroke {
            width,
            ..Stroke::default()
        };
        brush.set_color(self.palette.ink(token, alpha));
        surface.stroke_path(&path, &brush, &stroke, Self::plot_transform(), None);
    }
}
