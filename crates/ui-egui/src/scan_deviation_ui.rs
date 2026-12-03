//! Exact CAD-to-scan measurements, evaluated away from the interactive UI.
use crate::ui_kit::BackingTooltipExt as _;
use crate::{SolveApp, ui_kit};
use egui::{Color32, Stroke};
use serde_json::{Value, json};
use solidcraft_kernel::api::record::Vec3;
use solidcraft_kernel::manipulation_geometry as mg;
use std::sync::mpsc::{Receiver, TryRecvError};

type Stamp = (u64, usize, u64);
#[derive(Clone, Copy)]
enum Job {
    Inventory,
    Compare,
    Probe,
}
struct Pending {
    stamp: Stamp,
    kind: Job,
    receive: Receiver<Result<Value, String>>,
}
pub(crate) struct State {
    scan: String,
    cad: String,
    scans: Vec<String>,
    cads: Vec<String>,
    inventory: Option<Stamp>,
    pending: Option<Pending>,
    report: Option<(Stamp, Value)>,
    probes: Vec<(Stamp, Value)>,
    error: Option<String>,
    tolerance: f64,
    samples: usize,
    signed: bool,
    point: [f64; 3],
    pub(crate) show_samples: bool,
    selected_sample: Option<usize>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            scan: String::new(),
            cad: String::new(),
            scans: Vec::new(),
            cads: Vec::new(),
            inventory: None,
            pending: None,
            report: None,
            probes: Vec::new(),
            error: None,
            tolerance: 1.,
            samples: 512,
            signed: true,
            point: [0.; 3],
            show_samples: true,
            selected_sample: None,
        }
    }
}
fn tr(key: &str) -> &str {
    solidcraft_ui_text::tr(key)
}
fn stamp(app: &SolveApp) -> Stamp {
    (app.session.uid, std::sync::Arc::as_ptr(&app.session.doc) as usize, app.session.revision)
}
fn start(state: &mut State, app: &SolveApp, kind: Job, params: Value) {
    let mut scratch = app.session.scratch();
    let started = stamp(app);
    let (send, receive) = std::sync::mpsc::channel();
    match solidcraft_engine::kernel::kernel_thread("cad-scan-deviation").spawn(move || {
        let result = match kind {
            Job::Inventory => scratch
                .world_state()
                .map(|world| {
                    let mut scans = Vec::new();
                    let mut cads = Vec::new();
                    for body in &world.bodies {
                        if body.body.is_mesh() {
                            scans.push(body.name.clone());
                        } else {
                            cads.push(body.name.clone());
                        }
                    }
                    scans.sort();
                    cads.sort();
                    json!({"scans":scans,"cads":cads})
                })
                .map_err(|e| e.to_string()),
            Job::Compare => scratch.execute("scan.compare_cad", &params).map_err(|e| e.to_string()),
            Job::Probe => scratch.execute("scan.probe_cad", &params).map_err(|e| e.to_string()),
        };
        let _ = send.send(result);
    }) {
        Ok(_) => {
            state.pending = Some(Pending { stamp: started, kind, receive });
            state.error = None;
        }
        Err(e) => state.error = Some(e.to_string()),
    }
}
fn poll(state: &mut State, app: &SolveApp, ctx: &egui::Context) {
    let Some(pending) = state.pending.as_ref() else { return };
    let result = match pending.receive.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Disconnected) => Some(Err(tr("deviation.worker_failed").into())),
        Err(TryRecvError::Empty) => {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            None
        }
    };
    if let Some(result) = result {
        let Some(pending) = state.pending.take() else { return };
        if pending.stamp != stamp(app) {
            state.error = Some(tr("deviation.changed").into());
            return;
        }
        match result {
            Err(error) => {
                if matches!(pending.kind, Job::Inventory) {
                    state.inventory = Some(pending.stamp);
                }
                state.error = Some(error);
            }
            Ok(value) => match pending.kind {
                Job::Inventory => {
                    let names =
                        |key: &str| value[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>();
                    state.scans = names("scans");
                    state.cads = names("cads");
                    if !state.scans.contains(&state.scan) {
                        state.scan = state.scans.first().cloned().unwrap_or_default();
                    }
                    if !state.cads.contains(&state.cad) {
                        state.cad = state.cads.first().cloned().unwrap_or_default();
                    }
                    state.inventory = Some(pending.stamp);
                }
                Job::Compare => {
                    state.report = Some((pending.stamp, value));
                    state.selected_sample = None;
                }
                Job::Probe => {
                    if state.probes.len() >= 32 {
                        state.probes.remove(0);
                    }
                    state.probes.push((pending.stamp, value));
                }
            },
        }
    }
}
fn choice(ui: &mut egui::Ui, id: &str, label: &str, value: &mut String, choices: &[String]) {
    ui.horizontal(|ui| {
        ui.label(label);
        let current = value.clone();
        crate::ui_kit::dropdown_menu(ui, id, &current, |ui| {
            for name in choices {
                crate::ui_kit::choice_value(ui, value, name.clone(), name);
            }
        });
    });
}
fn metric(ui: &mut egui::Ui, key: &str, value: &Value, field: &str, suffix: &str) {
    if let Some(number) = value[field].as_f64() {
        ui.label(format!("{}: {number:.4} {suffix}", tr(key)));
    }
}
/// Returns true when the user closes the manager. Keep State to retain its last settings.
pub(crate) fn show(state: &mut State, app: &mut SolveApp, ctx: &egui::Context) -> bool {
    poll(state, app, ctx);
    let now = stamp(app);
    if state.inventory != Some(now) && state.pending.is_none() {
        start(state, app, Job::Inventory, json!({}));
    }
    let mut job = None;
    let closed = ui_kit::Window::new(egui::Id::unique("cad_scan_deviation"), "inspect", tr("deviation.title"))
        .placed(egui::Align2::RIGHT_TOP, egui::pos2(-22., 180.))
        .fields()
        .show_body(ctx, |ui: &mut egui::Ui| {
            ui.add(egui::Label::new(tr("deviation.help")).wrap());
            choice(ui, "deviation_scan", tr("deviation.scan"), &mut state.scan, &state.scans);
            choice(ui, "deviation_cad", tr("deviation.cad"), &mut state.cad, &state.cads);
            ui.horizontal(|ui| {
                ui.label(tr("deviation.tolerance"));
                crate::ui_kit::number_field(ui, &mut state.tolerance, 0.000001..=1e6, 0.01, " mm");
            });
            ui.horizontal(|ui| {
                ui.label(tr("deviation.samples"));
                crate::ui_kit::whole_number_field(ui, &mut state.samples, 1..=4096, "");
            });
            crate::ui_kit::checkbox(ui, tr("deviation.signed"), &mut state.signed).backing_on_hover_text(tr("deviation.signed_help"));
            let ready = state.pending.is_none() && state.inventory == Some(now);
            let compare = crate::ui_kit::button(
                ui,
                tr("deviation.measure"),
                crate::ui_kit::Button::Enabled(ready && !state.scan.is_empty() && !state.cad.is_empty()),
            );
            solidcraft_ui_registry::publish_handle("deviation:measure", compare.rect.center());
            if compare.clicked() {
                job = Some((
                    Job::Compare,
                    json!({"body":state.scan,"reference":state.cad,"samples":state.samples,"tolerance":state.tolerance,"signed":state.signed}),
                ));
            }
            if state.pending.is_some() {
                ui.spinner();
                ui.label(tr("deviation.processing"));
            }
            if let Some(error) = &state.error {
                ui.colored_label(solidcraft_theme::Tokens::get().warning, error);
            }
            if let Some((report_stamp, report)) = &state.report {
                ui.separator();
                ui.label(format!("{} → {}", report["body"].as_str().unwrap_or_default(), report["reference"].as_str().unwrap_or_default()));
                if *report_stamp != now {
                    ui.colored_label(solidcraft_theme::Tokens::get().warning, tr("deviation.stale"));
                }
                metric(ui, "deviation.rms", report, "rms_mm", "mm");
                metric(ui, "deviation.max", report, "max_absolute_mm", "mm");
                metric(ui, "deviation.mean", report, "mean_signed_mm", "mm");
                metric(ui, "deviation.coverage", report, "measured_coverage_percent", "%");
                metric(ui, "deviation.within", report, "within_tolerance_percent", "%");
                ui.label(format!("{}: {} / {}", tr("deviation.measured"), report["measured_samples"], report["requested_samples"]));
                ui.add(egui::Label::new(report["sign_convention"].as_str().unwrap_or_default()).wrap());
                ui.add(egui::Label::new(tr("deviation.sample_warning")).wrap());
                crate::ui_kit::checkbox(ui, tr("deviation.show_samples"), &mut state.show_samples);
                let tol = report["tolerance_mm"].as_f64().unwrap_or(1.);
                ui.horizontal(|ui| {
                    let signed = !report["sign_convention"].as_str().unwrap_or_default().starts_with("unsigned");
                    if signed {
                        ui.colored_label(sample_color(-2. * tol, tol), format!("< −{tol:.3} mm"));
                    }
                    ui.colored_label(sample_color(0., tol), if signed { format!("±{tol:.3} mm") } else { format!("0…{tol:.3} mm") });
                    ui.colored_label(sample_color(2. * tol, tol), format!("> +{tol:.3} mm"));
                });
                if let Some(sample) = state.selected_sample.and_then(|i| report["samples"].get(i)) {
                    metric(ui, "deviation.selected", sample, "distance_mm", "mm");
                    if crate::ui_kit::button(ui, tr("deviation.use_sample"), crate::ui_kit::Button::Normal).clicked()
                        && let Some(point) = point(sample, "point")
                    {
                        state.point = [point.x, point.y, point.z];
                    }
                }
            }
            ui.separator();
            ui.label(tr("deviation.probe"));
            ui.horizontal(|ui| {
                for (axis, value) in ["X", "Y", "Z"].into_iter().zip(&mut state.point) {
                    ui.label(axis);
                    crate::ui_kit::number_field(ui, value, -f64::MAX..=f64::MAX, 0.1, " mm");
                }
            });
            let probe = crate::ui_kit::button(ui, tr("deviation.probe_button"), crate::ui_kit::Button::Enabled(ready && !state.cad.is_empty()));
            solidcraft_ui_registry::publish_handle("deviation:probe", probe.rect.center());
            if probe.clicked() {
                job = Some((Job::Probe, json!({"reference":state.cad,"point":state.point,"signed":state.signed})));
            }
            for (index, (probe_stamp, probe)) in state.probes.iter().enumerate().rev().take(8) {
                let stale = if *probe_stamp == now { "" } else { tr("deviation.stale") };
                ui.label(format!("{} {}: {:.4} mm {stale}", tr("deviation.probe"), index + 1, probe["distance_mm"].as_f64().unwrap_or(f64::NAN)));
            }
            if crate::ui_kit::button(ui, tr("deviation.clear"), crate::ui_kit::Button::Normal).clicked() {
                state.probes.clear();
                state.report = None;
            }
        });
    if let Some((kind, params)) = job {
        start(state, app, kind, params);
        ctx.request_repaint();
    }
    closed
}
fn point(value: &Value, key: &str) -> Option<Vec3> {
    let coordinates = value.get(key)?.as_array()?;
    if coordinates.len() != 3 {
        return None;
    }
    let p = Vec3::new(coordinates.first()?.as_f64()?, coordinates.get(1)?.as_f64()?, coordinates.get(2)?.as_f64()?);
    (p.x.is_finite() && p.y.is_finite() && p.z.is_finite()).then_some(p)
}
fn sample_color(distance: f64, tolerance: f64) -> Color32 {
    if distance.abs() <= tolerance {
        solidcraft_theme::Tokens::get().form_success
    } else if distance < 0. {
        solidcraft_theme::Tokens::get().axis_z
    } else {
        solidcraft_theme::Tokens::get().error
    }
}
/// Draw measured samples only: the dots do not imply measurements between samples.
pub(crate) fn overlay(state: &State, app: &SolveApp, painter: &egui::Painter, proj: &crate::viewport::Proj) {
    let now = stamp(app);
    if let Some((started, report)) = &state.report
        && *started == now
        && state.show_samples
    {
        let tolerance = report["tolerance_mm"].as_f64().unwrap_or(1.);
        if let Some(samples) = report["samples"].as_array() {
            for (index, sample) in samples.iter().enumerate() {
                let Some(p) = point(sample, "point").and_then(|p| proj.to_screen(p)) else { continue };
                let Some(distance) = sample["distance_mm"].as_f64() else { continue };
                painter.circle_filled(p, if state.selected_sample == Some(index) { 5. } else { 2.5 }, sample_color(distance, tolerance));
                if state.selected_sample == Some(index)
                    && let Some(q) = point(sample, "nearest").and_then(|p| proj.to_screen(p))
                {
                    painter.line_segment([p, q], Stroke::new(2., solidcraft_theme::Tokens::get().warning));
                    painter.circle_stroke(q, 4., Stroke::new(2., solidcraft_theme::Tokens::get().warning));
                }
            }
        }
    }
    for (started, probe) in &state.probes {
        if *started != now {
            continue;
        }
        if let (Some(p), Some(q)) = (point(probe, "point").and_then(|p| proj.to_screen(p)), point(probe, "nearest").and_then(|p| proj.to_screen(p))) {
            painter.line_segment([p, q], Stroke::new(2., solidcraft_theme::Tokens::get().warning));
            painter.circle_filled(p, 4., solidcraft_theme::Tokens::get().warning);
            painter.circle_stroke(q, 4., Stroke::new(2., solidcraft_theme::Tokens::get().text));
        }
    }
}
/// Consume a primary click only when it hits an actual measured dot.
pub(crate) fn pick_sample(state: &mut State, app: &SolveApp, screen: egui::Pos2, proj: &crate::viewport::Proj) -> bool {
    let Some((started, report)) = &state.report else {
        return false;
    };
    if *started != stamp(app) || !state.show_samples {
        return false;
    }
    let Some(samples) = report["samples"].as_array() else {
        return false;
    };
    state.selected_sample = samples
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let p = proj.to_screen(point(s, "point")?)?;
            let distance = mg::screen_distance([f64::from(p.x), f64::from(p.y)], [f64::from(screen.x), f64::from(screen.y)]) as f32;
            (distance <= 8.).then_some((i, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|p| p.0);
    state.selected_sample.is_some()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finite_measurements_only_and_tolerance_boundary_is_green() {
        assert!(point(&json!({"point":[1.,2.,3.]}), "point").is_some());
        assert!(point(&json!({"point":[1.,2.]}), "point").is_none());
        assert_eq!(sample_color(-1., 1.), sample_color(1., 1.));
        assert_ne!(sample_color(-1.01, 1.), sample_color(1.01, 1.));
    }
}
