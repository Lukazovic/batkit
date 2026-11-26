//! "History" tab: power and charge over the last day/week/month.

use super::widgets::*;
use crate::agent::now_ts;
use crate::db::{AppEnergy, Db, Sample};
use crate::i18n::Lang;
use eframe::egui::{self, Color32, RichText};
use egui_plot::{GridInput, GridMark, Line, LineStyle, Plot, PlotPoints};
use std::time::{Duration, Instant};

/// A gap longer than this between two samples breaks the line (agent off, sleep).
const MAX_GAP_S: i64 = 300;
const MAX_POINTS: usize = 1200;
const RELOAD_EVERY: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Range {
    Day,
    Week,
    Month,
}

impl Range {
    pub fn secs(self) -> i64 {
        match self {
            Range::Day => 86_400,
            Range::Week => 7 * 86_400,
            Range::Month => 30 * 86_400,
        }
    }
}

pub struct HistoryTab {
    pub range: Range,
    samples: Vec<Sample>,
    apps: Vec<AppEnergy>,
    loaded: Option<(Range, Instant)>,
    error: Option<String>,
}

impl Default for HistoryTab {
    fn default() -> Self {
        Self {
            range: Range::Day,
            samples: Vec::new(),
            apps: Vec::new(),
            loaded: None,
            error: None,
        }
    }
}

/// Totals for the selected range.
#[derive(Default)]
pub struct Stats {
    pub on_battery_s: i64,
    pub energy_wh: f64,
    pub peak_w: Option<f64>,
}

impl Stats {
    pub fn from_samples(samples: &[Sample]) -> Stats {
        let mut s = Stats::default();
        for w in samples.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let dt = b.ts - a.ts;
            if dt <= 0 || dt > MAX_GAP_S || a.state != "discharging" || b.state != "discharging" {
                continue;
            }
            s.on_battery_s += dt;
            if let Some(p) = b.power_w {
                s.energy_wh += p * dt as f64 / 3600.0;
                s.peak_w = Some(s.peak_w.map_or(p, |m: f64| m.max(p)));
            }
        }
        s
    }

    pub fn avg_w(&self) -> Option<f64> {
        (self.on_battery_s > 0).then(|| self.energy_wh / (self.on_battery_s as f64 / 3600.0))
    }
}

/// Local hours since the epoch: multiples of 24 fall on local midnight.
fn tz_offset_s() -> i64 {
    i64::from(chrono::Local::now().offset().local_minus_utc())
}

fn to_x(ts: i64, tz: i64) -> f64 {
    (ts + tz) as f64 / 3600.0
}

fn from_x(x: f64, tz: i64) -> i64 {
    (x * 3600.0).round() as i64 - tz
}

fn time_spacer(input: GridInput) -> Vec<GridMark> {
    let (lo, hi) = input.bounds;
    let span = hi - lo;
    let step = [1.0, 2.0, 3.0, 6.0, 12.0, 24.0, 48.0, 72.0, 168.0]
        .into_iter()
        .find(|s| span / s <= 7.0)
        .unwrap_or(168.0);
    let mut marks = Vec::new();
    let mut v = (lo / step).ceil() * step;
    while v <= hi {
        marks.push(GridMark { value: v, step_size: step });
        v += step;
    }
    marks
}

fn axis_label(x: f64, step_h: f64, tz: i64, lang: Lang) -> String {
    let ts = from_x(x, tz);
    if step_h >= 24.0 {
        lang.day_month(ts)
    } else {
        lang.clock(ts)
    }
}

/// Averages samples into at most `max` buckets so long ranges stay fast to draw.
fn downsample(samples: &[Sample], max: usize) -> Vec<Sample> {
    if samples.len() <= max {
        return samples.to_vec();
    }
    let (first, last) = (samples[0].ts, samples[samples.len() - 1].ts);
    let width = ((last - first) / max as i64).max(1);
    let mut out: Vec<Sample> = Vec::with_capacity(max + 1);
    let mut acc: Vec<&Sample> = Vec::new();
    let flush = |acc: &mut Vec<&Sample>, out: &mut Vec<Sample>| {
        if acc.is_empty() {
            return;
        }
        let avg = |f: fn(&Sample) -> Option<f64>| {
            let v: Vec<f64> = acc.iter().filter_map(|s| f(s)).collect();
            (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
        };
        let mut s = acc[acc.len() / 2].clone();
        s.power_w = avg(|s| s.power_w);
        s.charge = avg(|s| s.charge);
        out.push(s);
        acc.clear();
    };
    let mut bucket = first / width;
    for s in samples {
        let b = s.ts / width;
        let state_changed = acc.last().is_some_and(|p| p.state != s.state);
        if b != bucket || state_changed {
            flush(&mut acc, &mut out);
            bucket = b;
        }
        acc.push(s);
    }
    flush(&mut acc, &mut out);
    out
}

/// Splits samples into line segments: a new one on every gap or state change.
fn segments(
    samples: &[Sample],
    tz: i64,
    value: fn(&Sample) -> Option<f64>,
    group: fn(&Sample) -> u8,
) -> Vec<(u8, Vec<[f64; 2]>)> {
    let mut out: Vec<(u8, Vec<[f64; 2]>)> = Vec::new();
    let mut prev: Option<&Sample> = None;
    for s in samples {
        let Some(v) = value(s) else {
            prev = None;
            continue;
        };
        let g = group(s);
        let p = [to_x(s.ts, tz), v];
        let continues = prev.is_some_and(|q| s.ts - q.ts <= MAX_GAP_S) && out.last().is_some_and(|l| l.0 == g);
        match out.last_mut() {
            Some(last) if continues => last.1.push(p),
            _ => {
                // join the new segment to the previous point so lines don't float apart
                let mut pts = Vec::new();
                if let (Some(q), Some(qv)) = (prev, prev.and_then(value)) {
                    if s.ts - q.ts <= MAX_GAP_S {
                        pts.push([to_x(q.ts, tz), qv]);
                    }
                }
                pts.push(p);
                out.push((g, pts));
            }
        }
        prev = Some(s);
    }
    out
}

impl HistoryTab {
    pub fn invalidate(&mut self) {
        self.loaded = None;
    }

    fn reload(&mut self, db: Option<&Db>) {
        let stale = match self.loaded {
            Some((r, at)) => r != self.range || at.elapsed() >= RELOAD_EVERY,
            None => true,
        };
        if !stale {
            return;
        }
        self.loaded = Some((self.range, Instant::now()));
        let Some(db) = db else { return };
        let since = now_ts() - self.range.secs();
        match db.samples_since(since).and_then(|s| Ok((s, db.top_apps_since(since, 8)?))) {
            Ok((s, apps)) => {
                self.samples = s;
                self.apps = apps;
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, db: Option<&Db>, lang: Lang) {
        let t = lang.t();
        self.reload(db);

        if segmented(
            ui,
            &mut self.range,
            &[(Range::Day, t.range_24h), (Range::Week, t.range_7d), (Range::Month, t.range_30d)],
        ) {
            self.reload(db);
        }
        ui.add_space(SP_S);

        if let Some(e) = &self.error {
            card(ui, |ui| {
                ui.label(RichText::new(t.db_error).color(pal().red).strong());
                ui.label(RichText::new(e).color(pal().weak));
            });
            return;
        }
        if self.samples.len() < 2 {
            card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(SP_L);
                    ui.label(RichText::new(t.no_history).color(pal().weak));
                    ui.add_space(SP_L);
                });
            });
            return;
        }

        let stats = Stats::from_samples(&self.samples);
        card(ui, |ui| {
            ui.columns(4, |cols| {
                stat(&mut cols[0], t.on_battery_time, &lang.duration(Some(stats.on_battery_s as f32)));
                stat(&mut cols[1], t.energy_used, &lang.num(Some(stats.energy_wh as f32), 1, "Wh"));
                stat(&mut cols[2], t.avg_power, &lang.num(stats.avg_w().map(|v| v as f32), 1, "W"));
                stat(&mut cols[3], t.peak_power, &lang.num(stats.peak_w.map(|v| v as f32), 1, "W"));
            });
        });
        ui.add_space(SP_M);

        let tz = tz_offset_s();
        let now = now_ts();
        let data = downsample(&self.samples, MAX_POINTS);
        let x_lo = to_x(now - self.range.secs(), tz);
        let x_hi = to_x(now, tz);

        // Power: discharge and charge drawn in different colours.
        card(ui, |ui| {
            section_title(ui, t.power);
            legend(ui, &[(pal().green, false, t.kind_discharge), (pal().blue, true, t.kind_charge)]);
            let segs = segments(&data, tz, |s| s.power_w, |s| match s.state.as_str() {
                "discharging" => 0,
                "charging" => 1,
                _ => 2,
            });
            plot(ui, "power", lang, tz, (x_lo, x_hi), None, "W", |p| {
                // Shape as well as colour: discharge is a filled solid line, charging is dashed.
                for (g, pts) in segs {
                    let line = Line::new(PlotPoints::from(pts)).width(1.6_f32);
                    p.line(match g {
                        0 => line.color(pal().green).fill(0.0_f32).name(t.kind_discharge),
                        1 => line.color(pal().blue).style(LineStyle::dashed_loose()).name(t.kind_charge),
                        _ => continue,
                    });
                }
            });
        });
        ui.add_space(SP_M);

        card(ui, |ui| {
            section_title(ui, t.top_period);
            ui.add_space(SP_XS);
            if self.apps.is_empty() {
                ui.label(RichText::new(t.no_app_data).color(pal().weak));
            } else {
                usage_rows(ui, &energy_rows(&self.apps, lang));
            }
        });
        ui.add_space(SP_M);

        card(ui, |ui| {
            section_title(ui, t.charge_chart);
            let segs = segments(&data, tz, |s| s.charge, |_| 0);
            plot(ui, "charge", lang, tz, (x_lo, x_hi), Some(100.0), "%", |p| {
                for (_, pts) in segs {
                    p.line(Line::new(PlotPoints::from(pts)).color(pal().violet).width(1.6_f32).fill(0.0_f32).name(t.charge_chart));
                }
            });
        });
    }
}

/// Legend entries drawn as short line samples (solid or dashed), matching the chart.
fn legend(ui: &mut egui::Ui, items: &[(Color32, bool, &str)]) {
    ui.horizontal(|ui| {
        for (c, dashed, name) in items {
            let (r, _) = ui.allocate_exact_size(egui::vec2(SP_L + SP_XS, SP_M), egui::Sense::hover());
            let stroke = egui::Stroke::new(2.0_f32, *c);
            let (a, b) = (r.left_center(), r.right_center());
            if *dashed {
                ui.painter().add(egui::Shape::dashed_line(&[a, b], stroke, 4.0, 3.0));
            } else {
                ui.painter().line_segment([a, b], stroke);
            }
            ui.label(RichText::new(*name).size(SMALL).color(pal().weak));
            ui.add_space(SP_S);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn plot(
    ui: &mut egui::Ui,
    id: &str,
    lang: Lang,
    tz: i64,
    (x_lo, x_hi): (f64, f64),
    y_max: Option<f64>,
    unit: &'static str,
    add: impl FnOnce(&mut egui_plot::PlotUi),
) {
    let mut plot = Plot::new(id);
    if let Some(max) = y_max {
        // fixed 0..max scale with 4 even steps (e.g. 0, 25, 50, 75, 100 %)
        plot = plot.include_y(max).y_grid_spacer(move |_| {
            (0..=4)
                .map(|i| GridMark { value: max * f64::from(i) / 4.0, step_size: max / 4.0 })
                .collect()
        });
    }
    plot
        .height(170.0)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .include_x(x_lo)
        .include_x(x_hi)
        .include_y(0.0)
        .set_margin_fraction(egui::vec2(0.0, 0.08))
        .link_cursor("history", true, false)
        .x_grid_spacer(time_spacer)
        .x_axis_formatter(move |m, _| axis_label(m.value, m.step_size, tz, lang))
        .y_axis_formatter(move |m, _| format!("{} {unit}", m.value))
        .y_axis_min_width(44.0)
        .label_formatter(move |name, p| {
            let when = lang.datetime(from_x(p.x, tz));
            let value = lang.num(Some(p.y as f32), 1, unit);
            if name.is_empty() {
                when
            } else {
                format!("{name}\n{when}\n{value}")
            }
        })
        .show(ui, add);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(ts: i64, p: f64, state: &str) -> Sample {
        Sample {
            ts,
            power_w: Some(p),
            charge: Some(50.0),
            energy_wh: None,
            state: state.into(),
            on_ac: false,
            brightness: None,
        }
    }

    #[test]
    fn stats_skip_gaps_and_charging() {
        let v = vec![
            s(0, 10.0, "discharging"),
            s(3600, 10.0, "discharging"), // 1 h gap → skipped
            s(3610, 20.0, "discharging"),
            s(3620, 30.0, "charging"),
        ];
        let st = Stats::from_samples(&v);
        assert_eq!(st.on_battery_s, 10);
        assert!((st.energy_wh - 20.0 * 10.0 / 3600.0).abs() < 1e-9);
        assert_eq!(st.peak_w, Some(20.0));
    }

    #[test]
    fn segments_break_on_gap_and_state() {
        let v = vec![s(0, 1.0, "discharging"), s(10, 1.0, "discharging"), s(1000, 1.0, "discharging"), s(1010, 1.0, "charging")];
        let segs = segments(&v, 0, |s| s.power_w, |s| (s.state == "charging") as u8);
        assert_eq!(segs.len(), 3);
    }
}
