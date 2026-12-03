use crate::{
    SolveApp,
    dialogs::{Dialog, Kind},
    gizmo::{self, Triad},
    viewport::Proj,
};
use egui::{Painter, Stroke};
use solidcraft_engine::Sel;
use solidcraft_kernel::api::record::Vec3;
use solidcraft_kernel::manipulation_geometry as mg;
use solidcraft_theme::Tokens;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub normal: Vec3,
    pub pivot: Vec3,
}

fn geometry(app: &SolveApp, d: &Dialog) -> Option<(Pose, f64, f64)> {
    let Kind::MeshEdit { command: "mesh.trim_plane" | "mesh.section", plane, ref amount, side, .. } = d.kind else { return None };
    let name = match d.inputs.first()?.items.first()? {
        Sel::Body { name } => name,
        Sel::Face { body, .. } => body,
        _ => return None,
    };
    let state = crate::open_meshing::shown_world(app);
    let bounds = crate::viewport::body_bounds(app, &state);
    let bbox = &bounds.iter().find(|(n, b)| n == name && !b.is_empty())?.1;
    let pose = d.cut_pose.unwrap_or(Pose { normal: *[Vec3::Z, Vec3::Y, Vec3::X].get(plane)?, pivot: bbox.center() });
    let offset = crate::length_input::eval(&app.session.doc, amount, solidcraft_engine::doc::expr::Kind::Length).ok()?;
    Some((
        Pose {
            pivot: Vec3::from(mg::plane_pivot([pose.normal.x, pose.normal.y, pose.normal.z], [pose.pivot.x, pose.pivot.y, pose.pivot.z], offset)),
            ..pose
        },
        bbox.diagonal().max(1.),
        if side == 0 { 1. } else { -1. },
    ))
}
fn tip(proj: &Proj, p: Pose, sign: f64) -> Option<(egui::Pos2, egui::Pos2)> {
    let anchor = proj.to_screen(p.pivot)?;
    let unit = (proj.cam.half_height() * 2. / proj.rect.height().max(1.) as f64).max(1e-8);
    let probe = proj.to_screen(p.pivot + p.normal * sign * unit * 155.)?;
    let [a, b] = mg::normal_arrow([f64::from(anchor.x), f64::from(anchor.y)], [f64::from(probe.x), f64::from(probe.y)]);
    Some((egui::pos2(a[0] as f32, a[1] as f32), egui::pos2(b[0] as f32, b[1] as f32)))
}
fn triad(p: Pose) -> Triad {
    Triad { center: p.pivot, frame: [Vec3::X, Vec3::Y, Vec3::Z], axes: [true; 3], rings: [true; 3], translate: true, rotate: true }
}
pub(crate) fn owns_pointer(app: &SolveApp, proj: &Proj, pt: egui::Pos2) -> bool {
    app.dialog.as_ref().and_then(|d| geometry(app, d)).is_some_and(|(p, _, s)| {
        gizmo::contains_pointer(proj, &triad(p), pt)
            || tip(proj, p, s).is_some_and(|(_, t)| mg::screen_distance([f64::from(t.x), f64::from(t.y)], [f64::from(pt.x), f64::from(pt.y)]) < 15.)
    })
}
pub(crate) fn show(app: &SolveApp, d: &mut Dialog, ui: &mut egui::Ui, painter: &Painter, proj: &Proj) {
    let Some((p, size, sign)) = geometry(app, d) else { return };
    let id = egui::Id::unique("mesh_cut_pose");
    let Some(square) = mg::plane_square([p.normal.x, p.normal.y, p.normal.z], [p.pivot.x, p.pivot.y, p.pivot.z], size * 0.48) else { return };
    let corners = square.map(|p| proj.to_screen(Vec3::from(p)));
    let color = Tokens::get().sel_edge;
    if let [Some(a), Some(b), Some(c), Some(e)] = corners {
        painter.extend(crate::viewport::projected_polygon(&[a, b, c, e], color.gamma_multiply(0.13), Stroke::new(1.5, color)));
    }
    let mut new_pose = None;
    if let Some(g) = gizmo::show(ui, painter, proj, id, &triad(p), crate::canvas::snap_step(proj.cam.half_height())) {
        if g.started {
            ui.data_mut(|m| m.insert_temp(id.with("base"), p));
        }
        let base = ui.data(|m| m.get_temp::<Pose>(id.with("base"))).unwrap_or(p);
        new_pose = Some(match g.change {
            gizmo::Change::Translate(delta) => Pose { pivot: base.pivot + delta, ..base },
            gizmo::Change::Rotate { axis, angle } => {
                Pose { normal: gizmo::apply(&gizmo::rotation([Vec3::X, Vec3::Y, Vec3::Z][axis], angle), base.normal), ..base }
            }
        });
    }
    if let Some((center, end)) = tip(proj, p, sign) {
        let a = mg::screen_direction([f64::from(center.x), f64::from(center.y)], [f64::from(end.x), f64::from(end.y)]);
        let direction = egui::vec2(a[0] as f32, a[1] as f32);
        painter.arrow(end - direction * 33., direction * 33., Stroke::new(3.0, color));
        let grab = end - direction * 4.;
        solidcraft_ui_registry::publish_handle("cut:depth", grab);
        let response = ui.interact(egui::Rect::from_center_size(grab, egui::vec2(28., 28.)), id.with("depth"), egui::Sense::drag());
        if response.drag_started() {
            ui.data_mut(|m| m.insert_temp(id.with("base"), p));
        }
        if response.dragged() {
            let base = ui.data(|m| m.get_temp::<Pose>(id.with("base"))).unwrap_or(p);
            let scale = proj.cam.half_height() * 2. / proj.rect.height().max(1.) as f64;
            let probe = scale * 16.;
            let per_mm = proj
                .to_screen(base.pivot + base.normal * sign * probe)
                .zip(proj.to_screen(base.pivot))
                .map(|(a, b)| (a - b).length() as f64 / probe)
                .unwrap_or(0.);
            let mm = if per_mm * scale > 0.15 { 1. / per_mm } else { scale };
            let delta = mg::axis_drag(
                [f64::from(response.total_drag_delta().unwrap_or_default().x), f64::from(response.total_drag_delta().unwrap_or_default().y)],
                [f64::from(direction.x), f64::from(direction.y)],
                1.,
            ) * mm
                * sign;
            new_pose = Some(Pose { pivot: base.pivot + base.normal * delta, ..base });
            crate::tool_modifiers::set_manipulator_dragging(true);
        }
    }
    if let Some(pose) = new_pose {
        if let Kind::MeshEdit { amount, .. } = &mut d.kind {
            *amount = crate::length_input::model(
                &app.session.doc,
                mg::plane_offset([pose.normal.x, pose.normal.y, pose.normal.z], [pose.pivot.x, pose.pivot.y, pose.pivot.z]),
            );
        }
        d.cut_pose = Some(pose);
    }
}
