//! Named scan selections. List validation runs beside the window and is revision-bound.
use crate::{SolveApp, ui_kit};
use serde_json::{Value, json};
use solidcraft_engine::Sel;
use solidcraft_kernel::manipulation_geometry as mg;
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, TryRecvError};

type Stamp = (u64, usize, u64);
type Pending = (Stamp, Receiver<Result<Value, String>>);

type Mesh = solidcraft_engine::geom::Mesh;
#[derive(Clone)]
pub(crate) struct VisibleMask {
    ranges: Vec<[u32; 2]>,
    variants: Vec<(std::sync::Arc<Mesh>, std::sync::Arc<Mesh>)>,
}
pub(crate) type VisibleMeshes = std::collections::HashMap<String, VisibleMask>;

/// Derived display-only geometry. Original facet indices, authored corner attributes and
/// document geometry stay unchanged; hidden triangles become degenerate display triangles.
#[derive(Default)]
pub(crate) struct Visibility {
    stamp: Option<Stamp>,
    pending: Option<(Stamp, Receiver<Result<VisibleMeshes, String>>)>,
    meshes: VisibleMeshes,
    generation: u64,
}

impl Visibility {
    pub(crate) fn replace(&mut self, meshes: VisibleMeshes) {
        if !same_masks(&self.meshes, &meshes) {
            self.generation = self.generation.wrapping_add(1);
        }
        self.meshes = meshes;
    }
}

pub(crate) fn refresh_visibility(app: &mut SolveApp, ctx: &egui::Context) {
    let stamp = (app.session.uid, std::sync::Arc::as_ptr(&app.session.doc) as usize, app.session.revision);
    let mut state = std::mem::take(&mut app.scan_region_visibility);
    if state.stamp.is_some_and(|old| old.0 != stamp.0) {
        // A new session can share immutable geometry with the previous one while keeping
        // different region visibility. Never show that previous session's mask.
        state.replace(Default::default());
        state.pending = None;
        state.stamp = None;
    }
    if !app.session.doc.saved_scan_regions.values().any(|region| region.hidden) {
        if !state.meshes.is_empty() {
            state.generation = state.generation.wrapping_add(1);
        }
        state.meshes.clear();
        state.pending = None;
        state.stamp = Some(stamp);
    } else {
        // Keep a validated mask while replacement validation runs. display_mesh only
        // applies it to the exact shared source Arc, so changed geometry never inherits it.
        if let Some((started, receive)) = &state.pending {
            match receive.try_recv() {
                Ok(result) => {
                    if *started == stamp {
                        match result {
                            Ok(meshes) => {
                                state.replace(meshes);
                            }
                            Err(error) => {
                                app.set_status(error, true);
                            }
                        }
                        state.stamp = Some(stamp);
                        ctx.request_repaint();
                    }
                    state.pending = None;
                }
                Err(TryRecvError::Disconnected) => {
                    state.pending = None;
                    state.stamp = Some(stamp);
                    app.set_status(tr("regions.worker_failed").to_owned(), true);
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
            }
        }
        if state.stamp != Some(stamp) && state.pending.is_none() {
            let mut scratch = app.session.scratch();
            let previous = state.meshes.clone();
            let (send, receive) = std::sync::mpsc::channel();
            match solidcraft_engine::kernel::kernel_thread("scan-region-visibility").spawn(move || {
                let result = visible_meshes(&mut scratch, &previous);
                let _ = send.send(result);
            }) {
                Ok(_) => {
                    state.pending = Some((stamp, receive));
                }
                Err(error) => {
                    app.set_status(error.to_string(), true);
                    state.stamp = Some(stamp);
                }
            }
        }
    }
    app.scan_region_visibility = state;
}

pub(crate) fn visible_meshes(session: &mut solidcraft_engine::Session, previous: &VisibleMeshes) -> Result<VisibleMeshes, String> {
    let listed = session.execute("mesh.region.list", &json!({})).map_err(|error| error.to_string())?;
    let mut by_body: std::collections::HashMap<String, (usize, Vec<[u32; 2]>)> = Default::default();
    if let Some(rows) = listed["regions"].as_array() {
        for row in rows.iter().filter(|row| row["hidden"] == true && row["stale"] == false) {
            let Some(name) = row["name"].as_str() else { continue };
            let Some(region) = session.doc.saved_scan_regions.get(name) else { continue };
            let entry = by_body.entry(region.body.clone()).or_insert_with(|| (region.source_triangles, Vec::new()));
            entry.1.extend_from_slice(&region.ranges);
        }
    }
    let world = session.world_state().map_err(|error| error.to_string())?;
    let mut output = VisibleMeshes::new();
    for (name, (count, ranges)) in by_body {
        let ranges = canonical_ranges(ranges);
        let Some(body) = world.body(&name) else { continue };
        let (mesh, _) = body.mesh_in_place();
        if mesh.triangle_count() != count {
            continue;
        }
        let world_mesh = body.mesh();
        let mut sources = vec![mesh];
        if !std::sync::Arc::ptr_eq(&sources[0], &world_mesh) {
            sources.push(world_mesh);
        }
        let masked = sources
            .into_iter()
            .map(|source| {
                if let Some(old) = previous.get(&name).filter(|old| old.ranges == ranges)
                    && let Some(variant) = old.variants.iter().find(|(original, _)| std::sync::Arc::ptr_eq(original, &source))
                {
                    return variant.clone();
                }
                let mut shown = (*source).clone();
                mg::mask_triangle_ranges_in_place(shown.triangle_indices_mut(), &ranges);
                (source, std::sync::Arc::new(shown))
            })
            .collect();
        output.insert(name, VisibleMask { ranges, variants: masked });
    }
    Ok(output)
}

fn canonical_ranges(mut ranges: Vec<[u32; 2]>) -> Vec<[u32; 2]> {
    ranges.sort_unstable();
    let mut output: Vec<[u32; 2]> = Vec::new();
    for range in ranges {
        if let Some(last) = output.last_mut()
            && range[0] <= last[1].saturating_add(1)
        {
            last[1] = last[1].max(range[1]);
        } else {
            output.push(range);
        }
    }
    output
}
fn same_masks(a: &VisibleMeshes, b: &VisibleMeshes) -> bool {
    a.len() == b.len()
        && a.iter().all(|(name, mask)| {
            b.get(name).is_some_and(|other| {
                mask.variants.len() == other.variants.len()
                    && mask.variants.iter().zip(&other.variants).all(|((_, shown), (_, next))| std::sync::Arc::ptr_eq(shown, next))
            })
        })
}

pub(crate) fn generation(app: &SolveApp) -> u64 {
    app.scan_region_visibility.generation
}

pub(crate) fn hidden(app: &SolveApp, body: &str) -> bool {
    app.scan_region_visibility.meshes.contains_key(body)
}

pub(crate) fn display_mesh(app: &SolveApp, body: &str, mesh: std::sync::Arc<Mesh>) -> std::sync::Arc<Mesh> {
    app.scan_region_visibility
        .meshes
        .get(body)
        .and_then(|mask| mask.variants.iter().find(|(source, _)| std::sync::Arc::ptr_eq(source, &mesh)))
        .map_or(mesh, |(_, shown)| shown.clone())
}

#[derive(Default)]
pub(crate) struct State {
    name: String,
    rename: String,
    selected: BTreeSet<String>,
    rows: Vec<Value>,
    stamp: Option<Stamp>,
    pending: Option<Pending>,
    error: Option<String>,
}

fn tr(key: &str) -> &str {
    solidcraft_ui_text::tr(key)
}

pub(crate) fn selection_params(app: &SolveApp) -> Option<Result<Value, String>> {
    app.dialog.as_ref().and_then(|d| d.facet_lasso.selection().map(|(body, _, _, _)| d.facet_lasso.params(body, &app.session)))
}
pub(crate) fn restore_recalled(app: &mut SolveApp, reply: &Value) -> Result<(), String> {
    let revision = reply["revision"].as_u64().ok_or("Saved selection has no canonical revision")?;
    if app.session.followed_revision() != Some(revision) {
        return Err("Saved selection revision is not ready; refresh the scan regions".into());
    }
    let body = reply["body"].as_str().filter(|b| !b.is_empty()).ok_or("Saved selection has no scan body")?.to_owned();
    let ranges = serde_json::from_value::<Vec<[u32; 2]>>(reply["ranges"].clone()).map_err(|e| e.to_string())?;
    app.session.selection = vec![Sel::Body { name: body.clone() }];
    app.start("mesh.isolate_facets");
    let dialog = app.dialog.as_mut().ok_or("The scan selection tool did not open")?;
    // Only the local mask/cache stamp uses the raw counter. Its command payload
    // independently requires the validated canonical revision above.
    dialog.facet_lasso.restore_ranges(body, ranges, app.session.revision);
    Ok(())
}
pub(crate) fn show(app: &mut SolveApp, ctx: &egui::Context) {
    if app.scan_regions.is_some() {
        app.session.design_revision();
    }
    let Some(mut state) = app.scan_regions.take() else { return };
    let stamp = (app.session.uid, std::sync::Arc::as_ptr(&app.session.doc) as usize, app.session.revision);
    if let Some((started, receiver)) = &state.pending {
        match receiver.try_recv() {
            Ok(reply) => {
                if *started == stamp {
                    match reply {
                        Ok(value) => {
                            state.rows = value["regions"].as_array().cloned().unwrap_or_default();
                            // Removed/renamed rows must not leave an invisible selected entry
                            // that prevents the next rename or combine action.
                            let names: BTreeSet<_> = state.rows.iter().filter_map(|row| row["name"].as_str()).collect();
                            state.selected.retain(|name| names.contains(name.as_str()));
                            state.stamp = Some(stamp);
                            state.error = None;
                        }
                        Err(error) => {
                            state.error = Some(error);
                            state.stamp = Some(stamp);
                        }
                    }
                }
                state.pending = None;
            }
            Err(TryRecvError::Disconnected) => {
                state.error = Some(tr("regions.worker_failed").into());
                state.pending = None;
                state.stamp = Some(stamp);
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
        }
    }
    if state.stamp != Some(stamp) && state.pending.is_none() {
        let mut scratch = app.session.scratch();
        let (send, receive) = std::sync::mpsc::channel();
        match solidcraft_engine::kernel::kernel_thread("scan-region-list").spawn(move || {
            let result = scratch.execute("mesh.region.list", &json!({})).map_err(|error| error.to_string());
            let _ = send.send(result);
        }) {
            Ok(_) => {
                state.pending = Some((stamp, receive));
            }
            Err(error) => {
                state.error = Some(error.to_string());
                state.stamp = Some(stamp);
            }
        }
    }
    let current = selection_params(app);
    let mut command: Option<(&str, Value)> = None;
    let mut recall = None;
    let valid_rows = state.stamp == Some(stamp) && state.pending.is_none();
    let (closed, action) = ui_kit::Window::new(egui::Id::unique("saved_scan_regions"), "component", tr("regions.title"))
        .placed(egui::Align2::LEFT_TOP, egui::pos2(290.0, 180.0))
        .fields()
        .show(ctx, true, |ui| {
            ui.add(egui::Label::new(tr("regions.help")).wrap());
            ui.horizontal(|ui| {
                ui.label(tr("regions.name"));
                let _ = crate::ui_kit::text_field_reserving(ui, &mut state.name, "", 0.).1;
                let button = crate::ui_kit::button(
                    ui,
                    tr("regions.save"),
                    crate::ui_kit::Button::Enabled(current.as_ref().is_some_and(Result::is_ok) && !state.name.trim().is_empty()),
                );
                solidcraft_ui_registry::publish_handle("regions:save", button.rect.center());
                if button.clicked()
                    && let Some(Ok(params)) = &current
                {
                    let mut params = params.clone();
                    params["name"] = json!(state.name);
                    command = Some(("mesh.region.save", params));
                }
            });
            if let Some(Err(error)) = &current {
                ui.add(egui::Label::new(error).wrap());
            }
            if state.pending.is_some() {
                ui.spinner();
            }
            if let Some(error) = &state.error {
                ui.add(egui::Label::new(error).wrap());
            }
            for row in &state.rows {
                let Some(name) = row["name"].as_str() else { continue };
                let stale = row["stale"].as_bool().unwrap_or(true);
                ui.separator();
                ui.horizontal(|ui| {
                    let mut selected = state.selected.contains(name);
                    if crate::ui_kit::checkbox(ui, name, &mut selected).changed() {
                        if selected {
                            state.selected.insert(name.to_owned());
                        } else {
                            state.selected.remove(name);
                        }
                    }
                    ui.label(format!("{} · {}", row["body"].as_str().unwrap_or_default(), row["facets"]));
                });
                if stale {
                    ui.add(egui::Label::new(format!("{}: {}", tr("regions.stale"), row["reason"].as_str().unwrap_or_default())).wrap());
                }
                ui.horizontal(|ui| {
                    let button = crate::ui_kit::button(ui, tr("regions.recall"), crate::ui_kit::Button::Enabled(valid_rows && !stale));
                    solidcraft_ui_registry::publish_handle(&format!("regions:recall:{name}"), button.rect.center());
                    if button.clicked() {
                        recall = Some(name.to_owned());
                    }
                    let hidden = row["hidden"].as_bool().unwrap_or(false);
                    if crate::ui_kit::button(
                        ui,
                        tr(if hidden { "regions.show" } else { "regions.hide" }),
                        crate::ui_kit::Button::Enabled(valid_rows && !stale),
                    )
                    .clicked()
                    {
                        command = Some(("mesh.region.visibility", json!({"name":name,"hidden":!hidden})));
                    }
                    if crate::ui_kit::button(ui, tr("regions.remove"), crate::ui_kit::Button::Normal).clicked() {
                        command = Some(("mesh.region.remove", json!({"name":name})));
                    }
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tr("regions.rename_to"));
                let _ = crate::ui_kit::text_field_reserving(ui, &mut state.rename, "", 0.).1;
                if crate::ui_kit::button(
                    ui,
                    tr("regions.rename"),
                    crate::ui_kit::Button::Enabled(state.selected.len() == 1 && !state.rename.trim().is_empty()),
                )
                .clicked()
                    && let Some(name) = state.selected.first()
                {
                    command = Some(("mesh.region.rename", json!({"name":name,"new_name":state.rename})));
                }
            });
            if crate::ui_kit::button(
                ui,
                tr("regions.combine"),
                crate::ui_kit::Button::Enabled(valid_rows && state.selected.len() > 1 && !state.name.trim().is_empty()),
            )
            .clicked()
            {
                command = Some(("mesh.region.combine", json!({"name":state.name,"names":state.selected})));
            }
        });
    if closed || action != ui_kit::Action::None {
        return;
    }
    if let Some(name) = recall {
        match app.run("mesh.region.recall", json!({"name":name})) {
            Ok(reply) => {
                if let Err(error) = restore_recalled(app, &reply) {
                    state.error = Some(error);
                }
            }
            Err(error) => {
                state.error = Some(error);
            }
        }
    }
    if let Some((id, params)) = command {
        match app.run(id, params) {
            Ok(_) => {
                state.stamp = None;
                state.error = None;
            }
            Err(error) => {
                state.error = Some(error);
            }
        }
    }
    app.scan_regions = Some(state);
}
