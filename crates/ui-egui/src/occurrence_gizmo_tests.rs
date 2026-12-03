//! Moving a component with Move/Copy's triad from its Browser menu: the component moves by its
//! placement when OK is pressed, as typed values move it, independent of clipboard paste.
use crate::{
    context_menu::{self, Target},
    dialogs::Kind,
    scenario::Harness,
};
use serde_json::json;
use solidcore_record::Vec3;
use solidcraft_engine::geom::prelude::*;
use solidcraft_engine::{Sel, doc};

/// Opens Move/Copy on the component placed at `path` from its Browser menu.
fn open_move(h: &mut Harness, path: Vec<u64>) {
    let target = Target::Occurrence { path: path.clone() };
    let item = context_menu::items(&h.app, &target).into_iter().find(|item| item.id == "ui.moveOccurrence").unwrap();
    context_menu::run_item(&mut h.app, &item, egui::Pos2::ZERO);
    h.frames(3);
    assert_eq!(crate::dialogs_move::moving(&h.app), Some(path), "Move/Copy opens on the component");
}

/// The open Move/Copy dialog's X distance (mm) and angles (degrees).
fn values(h: &Harness) -> (f64, [f64; 3]) {
    let Some(Kind::Move { x, rx, ry, rz, .. }) = h.app.dialog.as_ref().map(|d| &d.kind) else { panic!("no Move/Copy open") };
    let number = |s: &str, unit: &str| s.trim_end_matches(unit).trim().parse::<f64>().unwrap();
    (number(x, "mm"), [rx, ry, rz].map(|a| number(a, "deg")))
}

fn press_ok(h: &mut Harness) {
    h.step(&json!({"click": {"handle": "dialog:ok"}})).unwrap();
    h.settle();
    assert!(h.app.dialog.is_none(), "{:?}", h.app.dialog.as_ref().and_then(|d| d.error.clone()));
}

fn origin(h: &Harness, path: &[u64]) -> Vec3 {
    doc::apply_point(&h.app.session.occurrence_placement(path).unwrap().world, Vec3::ZERO)
}

#[test]
fn occurrence_gizmo_drag_matches_numeric_input_and_preserves_joints_capture_and_undo() {
    let mut h = Harness::new();
    let part = h.app.run("component.create", json!({"name":"Block","grounded":false})).unwrap();
    let first = part["occurrence"].as_u64().unwrap();
    h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
    h.app.run("component.activate", json!({"component":0})).unwrap();
    let second = h.app.run("occurrence.copy", json!({"occurrence":first,"translate":[50,0,0]})).unwrap()["occurrence"].as_u64().unwrap();
    h.app
        .run(
            "joint.create",
            json!({"name":"Fixed peer","type":"rigid","flip":true,"a":{"occurrence":0,"point":[50,0,0]},"b":{"occurrence":second,"point":[50,0,0]}}),
        )
        .unwrap();
    let joints = serde_json::to_value(&h.app.session.doc.assembly.joints).unwrap();
    let original = h.app.session.doc.to_json();
    let initial = origin(&h, &[first]);
    let peer = origin(&h, &[second]);
    h.app.cam.target = initial;
    h.app.cam.distance = 100.;
    h.frames(3);
    open_move(&mut h, vec![first]);
    let camera = h.app.cam;
    let start = crate::gizmo::handle_point("x", Vec3::ZERO, 60.).unwrap();
    let end = start + Vec3::X * 12.;
    h.step(&json!({"drag":[{"world":[start.x,start.y,start.z]},{"world":[end.x,end.y,end.z]}],"steps":12})).unwrap();
    h.frames(3);
    let (dragged, _) = values(&h);
    assert!(dragged > 1., "the arrow sets the X distance: {dragged}");
    assert_eq!(h.app.session.doc.to_json(), original, "nothing moves before OK: the preview draws it");
    assert!(h.app.session.pending_moves.is_empty());
    press_ok(&mut h);
    let arrow = origin(&h, &[first]);
    assert!((arrow.x - initial.x - dragged).abs() < 1e-6, "the arrow moves this occurrence: {initial:?}->{arrow:?}");
    assert_eq!(h.app.cam, camera);
    assert!(h.app.session.pending_moves.is_empty(), "Capture All Positions is ticked at first");
    assert_eq!(origin(&h, &[second]), peer);
    assert_eq!(serde_json::to_value(&h.app.session.doc.assembly.joints).unwrap(), joints);
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(h.app.session.doc.to_json(), original, "one undo takes the move back");

    open_move(&mut h, vec![first]);
    if let Some(Kind::Move { x, .. }) = h.app.dialog.as_mut().map(|d| &mut d.kind) {
        *x = format!("{dragged} mm");
    }
    h.frames(2);
    press_ok(&mut h);
    let numeric = origin(&h, &[first]);
    assert!((numeric - arrow).len() < 1e-6, "numeric and arrow routes must agree: {numeric:?}, {arrow:?}");
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(h.app.session.doc.to_json(), original);
    h.app.run("edit.redo", json!({})).unwrap();
    assert!((origin(&h, &[first]) - numeric).len() < 1e-6);
    assert_eq!(serde_json::to_value(&h.app.session.doc.assembly.joints).unwrap(), joints);
    assert!(!h.app.session.selection.contains(&Sel::Occurrence { path: vec![second] }));
}

fn handles_fixture() -> (Harness, u64) {
    let mut h = Harness::new();
    h.app.home.open = false;
    let part = h.app.run("component.create", json!({"name":"Handle fixture","grounded":false})).unwrap();
    let id = part["occurrence"].as_u64().unwrap();
    h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
    h.app.run("component.activate", json!({"component":0})).unwrap();
    open_move(&mut h, vec![id]);
    h.app.dialog.as_mut().unwrap().extra.insert("handle_frame".into(), json!(doc::IDENTITY));
    // Keep geometry targets clear of the right-side Move panel and coordinate dock.
    h.call("ui.camera", json!({"target":[20,20,5],"distance":120,"yaw":0.7,"pitch":0.5,"roll":0}));
    h.frames(3);
    (h, id)
}
fn handles_click(h: &mut Harness, handle: &str) {
    if handle == "move:canvas-value" {
        let at = h.ctx.read_response(egui::Id::unique("sc_canvas_value")).expect("native Move canvas value").rect.center();
        h.step(&json!({"click":[at.x,at.y]})).unwrap();
    } else {
        h.step(&json!({"click":{"handle":handle}})).unwrap();
    }
    h.frames(2);
}
fn handles_position(h: &Harness, id: u64) -> Vec3 {
    doc::apply_point(&preview_world(h, id), Vec3::ZERO)
}
fn preview_world(h: &Harness, id: u64) -> doc::Mat {
    let original = h.app.session.occurrence_placement(&[id]).unwrap().world;
    let Some(d) = h.app.dialog.as_ref().filter(|_| crate::dialogs_move::moving(&h.app) == Some(vec![id])) else { return original };
    let mut preview = h.app.session.scratch();
    for (command, params) in crate::dialogs_move::commands(&h.app, d).unwrap() {
        preview.execute(&command, &params).unwrap();
    }
    preview.occurrence_placement(&[id]).unwrap().world
}
fn handles_frame(h: &Harness) -> doc::Mat {
    let t = crate::dialogs_move::triad(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
    let mut frame = crate::move_handles::at(t.center);
    for (i, axis) in t.frame.iter().enumerate() {
        frame[i] = [axis.x, axis.y, axis.z, 0.];
    }
    frame
}
fn set_distance(h: &mut Harness, id: u64, axis: usize, value: f64) {
    let d = h.app.dialog.as_mut().unwrap();
    if d.inputs[0].items.is_empty() {
        d.inputs[0].items = vec![Sel::Occurrence { path: vec![id] }];
    }
    let Kind::Move { x, y, z, .. } = &mut d.kind else { panic!("native Move") };
    *[x, y, z][axis] = format!("{value} mm");
    h.frames(3);
}
#[test]
fn component_handles_only_reorients_without_moving_and_local_x_follows_new_frame() {
    let (mut h, id) = handles_fixture();
    let original = h.app.session.doc.to_json();
    let initial = handles_position(&h, id);
    handles_click(&mut h, "move:handles_only");
    assert!((h.app.dialog.as_ref().unwrap().extra["handles_only"] == true));
    let dock = crate::scenario::rect_of("move-handles:pose-dock").expect("independent pose dock");
    assert!(dock.center().x > h.app.viewport.rect.unwrap().center().x, "pose dock belongs on the right");
    let frame = crate::move_handles::turn(&crate::move_handles::at(Vec3::new(12., 7., 3.)), 2, std::f64::consts::FRAC_PI_2);
    h.app.dialog.as_mut().unwrap().extra.insert("handle_frame".into(), json!(frame));
    h.frames(2);
    assert_eq!(handles_position(&h, id), initial);
    assert_eq!(h.app.session.doc.to_json(), original);
    assert!(h.app.session.pending_moves.is_empty());
    handles_click(&mut h, "move:handles_only");
    assert!(!(h.app.dialog.as_ref().unwrap().extra["handles_only"] == true));
    assert_eq!(handles_position(&h, id), initial, "unchecking must not jump");
    set_distance(&mut h, id, 0, 14.);
    assert!((handles_position(&h, id) - initial - Vec3::Y * 14.).len() < 1e-8);
    handles_click(&mut h, "dialog:cancel");
    assert_eq!(handles_position(&h, id), initial);
}

#[test]
fn component_axis_canvas_value_accepts_units_without_moving_part_in_handles_only() {
    let (mut h, id) = handles_fixture();
    handles_click(&mut h, "move:handles_only");
    let original = h.app.session.doc.to_json();
    handles_click(&mut h, "move_x");
    assert!(h.ctx.read_response(egui::Id::unique("sc_canvas_value")).is_some());
    h.step(&json!({"text":"1 cm + 2 mm"})).unwrap();
    h.frames(3);
    let frame = handles_frame(&h);
    assert!((crate::move_handles::origin(&frame) - Vec3::X * 12.).len() < 1e-8);
    assert_eq!(h.app.session.doc.to_json(), original);
    assert!(h.app.session.pending_moves.is_empty());
    assert!((handles_position(&h, id) - Vec3::ZERO).len() < 1e-9);
    handles_click(&mut h, "move:canvas-value");
    h.step(&json!({"key":"A","ctrl":true})).unwrap();
    h.step(&json!({"text":"2 cm"})).unwrap();
    h.frames(3);
    let frame = handles_frame(&h);
    assert!((crate::move_handles::origin(&frame) - Vec3::X * 20.).len() < 1e-8, "editing replaces the offset without accumulating it");
}

#[test]
fn component_axis_canvas_value_moves_part_and_cancel_restores_placement() {
    let (mut h, id) = handles_fixture();
    let initial = handles_position(&h, id);
    handles_click(&mut h, "move_x");
    assert!(h.ctx.read_response(egui::Id::unique("sc_canvas_value")).is_some());
    h.step(&json!({"text":"7 mm"})).unwrap();
    h.frames(3);
    assert!((handles_position(&h, id) - initial - Vec3::X * 7.).len() < 1e-8);
    handles_click(&mut h, "dialog:cancel");
    assert!((handles_position(&h, id) - initial).len() < 1e-8);
}

#[test]
fn component_rotation_canvas_value_keeps_handle_origin_fixed() {
    let (mut h, _) = handles_fixture();
    handles_click(&mut h, "move:handles_only");
    let origin = Vec3::new(12., 7., 3.);
    h.app.dialog.as_mut().unwrap().extra.insert("handle_frame".into(), json!(crate::move_handles::at(origin)));
    h.frames(3);
    handles_click(&mut h, "move_rz");
    assert!(h.ctx.read_response(egui::Id::unique("sc_canvas_value")).is_some());
    h.step(&json!({"text":"90 deg"})).unwrap();
    h.frames(3);
    let frame = handles_frame(&h);
    assert!((crate::move_handles::origin(&frame) - origin).len() < 1e-8);
    assert!((crate::move_handles::axes(&frame)[0] - Vec3::Y).len() < 1e-8);
    assert!(h.app.session.pending_moves.is_empty());
}
#[test]
fn component_csys_alignment_matches_full_frame_and_apply_is_scoped() {
    let (mut h, id) = handles_fixture();
    let other = h.app.run("occurrence.copy", json!({"occurrence":id,"translate":[40,0,0]})).unwrap()["occurrence"].as_u64().unwrap();
    h.app.run("occurrence.move", json!({"occurrence":other,"translate":[0,9,0],"capture":false})).unwrap();
    let other_pending = h.app.session.pending_moves[&other];
    let source = crate::move_handles::turn(&crate::move_handles::at(Vec3::new(10., 20., 30.)), 2, 0.7);
    h.app.dialog.as_mut().unwrap().extra.insert("handle_frame".into(), json!(source));
    h.app.dialog.as_mut().unwrap().extra.insert("target_frame".into(), json!("world"));
    h.frames(2);
    let old = h.app.session.occurrence_placement(&[id]).unwrap().world;
    let expected = doc::mat_mul(&solidcraft_engine::origins::frame_delta(&source, &doc::IDENTITY).unwrap(), &old);
    handles_click(&mut h, "move-handles:align");
    let actual = preview_world(&h, id);
    for i in 0..4 {
        for j in 0..4 {
            assert!((actual[i][j] - expected[i][j]).abs() < 1e-8);
        }
    }
    handles_click(&mut h, "dialog:apply");
    assert!(h.app.dialog.is_some());
    assert!(!h.app.session.pending_moves.contains_key(&id));
    assert_eq!(h.app.session.pending_moves[&other], other_pending);
    let committed = origin(&h, &[id]);
    set_distance(&mut h, id, 0, 5.);
    handles_click(&mut h, "dialog:cancel");
    assert!((handles_position(&h, id) - committed).len() < 1e-8);
    assert_eq!(h.app.session.pending_moves[&other], other_pending);
}
#[test]
fn component_stale_csys_is_retained_and_refuses_alignment() {
    let (mut h, id) = handles_fixture();
    let initial = handles_position(&h, id);
    h.app.dialog.as_mut().unwrap().extra.insert("target_frame".into(), json!("joint:deleted:123"));
    h.frames(3);
    assert_eq!(h.app.dialog.as_ref().unwrap().extra["target_frame"], "joint:deleted:123");
    handles_click(&mut h, "move-handles:align");
    assert_eq!(handles_position(&h, id), initial);
    assert!(h.app.session.pending_moves.is_empty());
}
#[test]
fn component_rotation_precision_covers_tiny_and_half_turns() {
    for axis in [Vec3::X, Vec3::Y, Vec3::new(1., -2., 3.).normalized().unwrap()] {
        for angle in [1e-13, 1e-11, 1e-10, 1e-9, 1e-6, 0.7, std::f64::consts::PI] {
            let r = crate::gizmo::rotation(axis, angle);
            let (a, t) = crate::gizmo::axis_angle(&r);
            let back = crate::gizmo::rotation(a, t);
            for i in 0..3 {
                for j in 0..3 {
                    assert!((r[i][j] - back[i][j]).abs() < 1e-14, "angle={angle}, axis={axis:?}");
                }
            }
        }
    }
}
#[test]
fn component_preferences_restore_and_respect_disabled_memory() {
    let (mut h, id) = handles_fixture();
    h.app.preferences.remember_dialog_values = true;
    handles_click(&mut h, "move:handles_only");
    handles_click(&mut h, "dialog:apply");
    h.settle();
    assert_eq!(h.app.preferences.command_dialog_values["solid.move"]["confirmation"], "apply");
    h.app.dialog = None;
    open_move(&mut h, vec![id]);
    assert_eq!(h.app.dialog.as_ref().unwrap().extra["handles_only"], true);
    h.app.preferences.remember_dialog_values = false;
    let saved = h.app.preferences.command_dialog_values["solid.move"].clone();
    h.app.dialog = None;
    open_move(&mut h, vec![id]);
    assert_ne!(h.app.dialog.as_ref().unwrap().extra.get("handles_only"), Some(&json!(true)));
    handles_click(&mut h, "dialog:cancel");
    assert_eq!(h.app.preferences.command_dialog_values["solid.move"], saved);
}

#[test]
fn component_visible_arrow_moves_handles_only_then_middle_apply_keeps_tool() {
    let (mut h, id) = handles_fixture();
    let initial = handles_position(&h, id);
    handles_click(&mut h, "move:handles_only");
    let start = crate::gizmo::handle_point("x", Vec3::ZERO, 60.).unwrap();
    let end = start + Vec3::X * 12.;
    h.step(&json!({"drag":[{"world":[start.x,start.y,start.z]},{"world":[end.x,end.y,end.z]}],"steps":12})).unwrap();
    h.frames(2);
    let frame = handles_frame(&h);
    assert!(crate::move_handles::origin(&frame).x > 1., "visible arrow must move handles");
    assert_eq!(handles_position(&h, id), initial);
    assert!(h.app.session.pending_moves.is_empty());
    handles_click(&mut h, "move:handles_only");
    set_distance(&mut h, id, 0, 7.);
    h.call("ui.move", json!({"x":500,"y":700}));
    h.frames(2);
    h.call("ui.click", json!({"x":500,"y":700,"button":"middle"}));
    h.frames(2);
    assert!(h.app.dialog.is_some());
    assert!(!h.app.session.pending_moves.contains_key(&id));
    assert!((handles_position(&h, id) - initial - Vec3::X * 7.).len() < 1e-8);
}
#[test]
fn component_cancel_restores_preview_that_existed_before_tool_opened() {
    let (mut h, id) = handles_fixture();
    h.app.dialog = None;
    h.app.run("occurrence.move", json!({"occurrence":id,"translate":[3,4,5],"capture":false})).unwrap();
    let before = h.app.session.pending_moves[&id];
    open_move(&mut h, vec![id]);
    h.app.dialog.as_mut().unwrap().extra.insert("handle_frame".into(), json!(doc::IDENTITY));
    h.frames(2);
    handles_click(&mut h, "move:handles_only");
    h.app.dialog.as_mut().unwrap().extra.insert("handle_frame".into(), json!(crate::move_handles::at(Vec3::new(20., 30., 40.))));
    handles_click(&mut h, "move:handles_only");
    set_distance(&mut h, id, 1, 8.);
    handles_click(&mut h, "dialog:cancel");
    assert_eq!(h.app.session.pending_moves[&id], before);
}

#[test]
fn component_geometry_origin_picker_uses_visible_exact_vertex() {
    let (mut h, id) = handles_fixture();
    h.app.run("occurrence.copy", json!({"occurrence":id,"translate":[30,30,0]})).unwrap();
    h.app.cam.distance = 160.;
    h.frames(3);
    handles_click(&mut h, "move:handles_only");
    handles_click(&mut h, "move-snap:origin");
    assert!(crate::move_handle_snap::active_owner(&h.ctx).is_some());
    h.step(&json!({"click":{"world":[40.,40.,10.]}})).unwrap();
    h.frames(3);
    let frame = handles_frame(&h);
    let at = crate::move_handles::origin(&frame);
    assert!((at - Vec3::new(40., 40., 10.)).len() < 1e-7, "visible vertex pick returned {at:?}");
    assert!(h.app.session.pending_moves.is_empty());
    assert!((handles_position(&h, id) - Vec3::ZERO).len() < 1e-9);
}

#[test]
fn component_center_click_arms_snap_and_center_drag_snaps_to_geometry() {
    let (mut h, id) = handles_fixture();
    h.app.run("occurrence.copy", json!({"occurrence":id,"translate":[30,30,0]})).unwrap();
    h.app.cam.distance = 160.;
    h.frames(3);
    handles_click(&mut h, "move:handles_only");
    h.app.dialog.as_mut().unwrap().extra.insert("handle_frame".into(), json!(crate::move_handles::at(Vec3::new(25., 25., 0.))));
    h.frames(3);
    h.step(&json!({"click":{"handle":"move_ball"}})).unwrap();
    h.frames(2);
    assert!(crate::move_handle_snap::active_owner(&h.ctx).is_some(), "centre click arms geometry picker");
    handles_click(&mut h, "move-snap:cancel");
    let start = crate::gizmo::handle_point("ball", Vec3::ZERO, 0.).unwrap();
    h.step(&json!({"drag":[{"world":[start.x,start.y,start.z]},{"world":[40.,40.,10.]}],"steps":20})).unwrap();
    h.frames(3);
    let frame = handles_frame(&h);
    let at = crate::move_handles::origin(&frame);
    assert!((at - Vec3::new(40., 40., 10.)).len() < 1e-7, "centre drag selected {at:?}");
    assert!(h.app.session.pending_moves.is_empty());
}

#[test]
fn component_virtual_corner_mode_arms_two_edge_pick_and_keeps_geometry_stationary() {
    let (mut h, id) = handles_fixture();
    h.app.run("occurrence.copy", json!({"occurrence":id,"translate":[30,30,0]})).unwrap();
    h.app.cam.distance = 160.;
    h.frames(3);
    handles_click(&mut h, "move:handles_only");
    handles_click(&mut h, "move-snap:mode");
    h.step(&json!({"widget":"Virtual intersection"})).unwrap();
    h.frames(3);
    assert!(crate::move_handle_snap::active(&h.ctx), "selecting the mode must arm the picker");
    h.step(&json!({"click":{"world":[5.,10.,10.]}})).unwrap();
    h.frames(3);
    assert!(crate::move_handle_snap::active(&h.ctx), "first edge must not commit a move");
    h.step(&json!({"click":{"world":[40.,35.,10.]}})).unwrap();
    h.frames(3);
    assert!(!crate::move_handle_snap::active(&h.ctx), "second edge must complete the virtual corner");
    let frame = handles_frame(&h);
    let at = crate::move_handles::origin(&frame);
    assert!((at - Vec3::new(40., 10., 10.)).len() < 1e-7, "extended lines meet in empty space: {at:?}");
    assert!(h.app.session.pending_moves.is_empty());
    assert!((handles_position(&h, id) - Vec3::ZERO).len() < 1e-9);
}

#[test]
fn component_face_center_picker_snaps_cylinder_and_cone_without_moving_part() {
    for (command, params, surface_point) in [
        ("solid.cylinder", json!({"diameter":10,"height":20,"base":[35,35,0]}), [40., 35., 10.]),
        ("solid.cone", json!({"radius":8,"top_radius":2,"height":20,"base":[35,35,0]}), [40., 35., 10.]),
    ] {
        let (mut h, id) = handles_fixture();
        h.app.run(command, params).unwrap();
        h.app.cam.distance = 160.;
        h.frames(3);
        handles_click(&mut h, "move:handles_only");
        handles_click(&mut h, "move-snap:mode");
        h.step(&json!({"widget":"Circle / face center"})).unwrap();
        h.frames(3);
        assert!(crate::move_handle_snap::active(&h.ctx));
        h.step(&json!({"click":{"world":surface_point}})).unwrap();
        h.frames(3);
        assert!(!crate::move_handle_snap::active(&h.ctx), "face centre pick must complete for {command}");
        let frame = handles_frame(&h);
        let at = crate::move_handles::origin(&frame);
        assert!((at - Vec3::new(35., 35., 10.)).len() < 1e-7, "axis midpoint for {command}: {at:?}");
        assert!(h.app.session.pending_moves.is_empty());
        assert!((handles_position(&h, id) - Vec3::ZERO).len() < 1e-9);
        handles_click(&mut h, "move:handles_only");
        handles_click(&mut h, "move-snap:origin");
        h.step(&json!({"click":{"world":surface_point}})).unwrap();
        h.frames(3);
        assert!(
            (handles_position(&h, id) - Vec3::ZERO).len() < 1e-9,
            "toggling handles-only must preserve Center mode, not move to the face surface"
        );
    }
}

#[test]
fn component_axis_handle_click_aligns_planar_face_even_in_center_snap_mode() {
    let (mut h, id) = handles_fixture();
    h.app.run("solid.box", json!({"length":10,"width":10,"height":10,"corner":[50,40,0]})).unwrap();
    h.call("ui.camera", json!({"target":[30,20,5],"distance":180,"yaw":0.7,"pitch":0.5,"roll":0}));
    h.frames(3);
    handles_click(&mut h, "move:handles_only");
    handles_click(&mut h, "move-snap:mode");
    h.step(&json!({"widget":"Circle / face center"})).unwrap();
    h.frames(2);
    let before = h.app.session.doc.to_json();
    let origin = h.app.dialog.as_ref().and_then(|d| crate::dialogs_move::triad(&h.app, d)).unwrap().center;
    handles_click(&mut h, "move_x");
    h.step(&json!({"click":{"world":[55.,45.,10.]}})).unwrap();
    h.frames(3);
    let t = h.app.dialog.as_ref().and_then(|d| crate::dialogs_move::triad(&h.app, d)).unwrap();
    assert!((t.frame[0] - Vec3::Z).len() < 1e-8, "selected X aligns with planar face normal: {:?}", t.frame);
    assert!((t.center - origin).len() < 1e-8);
    assert_eq!(h.app.session.doc.to_json(), before);
    assert!(h.app.session.pending_moves.is_empty());
    assert!((handles_position(&h, id) - Vec3::ZERO).len() < 1e-9);
}

fn hover_move_target(h: &mut crate::scenario::Harness, point: [f64; 3]) {
    h.step(&json!({"move":{"world":point}})).unwrap();
    h.frames(12);
}
fn assert_move_candidate_at(h: &mut crate::scenario::Harness, point: [f64; 3]) {
    let screen = h.call("ui.worldToScreen", json!({"points":[point]}));
    let target = &screen["result"][0];
    let x = target[0].as_f64().unwrap();
    let y = target[1].as_f64().unwrap();
    let handles = h.call("ui.handles", json!({"prefix":"move-snap:candidate:"}));
    assert!(
        handles["result"]
            .as_array()
            .unwrap()
            .iter()
            .any(|handle| { (handle["x"].as_f64().unwrap() - x).hypot(handle["y"].as_f64().unwrap() - y) < 2. }),
        "No visible inferred marker at {point:?}: {handles}"
    );
}
#[test]
fn component_automatic_hover_exposes_clickable_face_and_circle_centers() {
    for active in [false, true] {
        for (hover, expected) in [([40., 35., 10.], [35., 35., 10.]), ([40., 35., 20.], [35., 35., 20.])] {
            let (mut h, id) = handles_fixture();
            h.app.run("solid.cylinder", json!({"diameter":10,"height":20,"base":[35,35,0]})).unwrap();
            h.app.cam.distance = 160.;
            h.frames(3);
            handles_click(&mut h, "move:handles_only");
            if active {
                handles_click(&mut h, "move-snap:origin");
            }
            let before = h.app.session.doc.to_json();
            hover_move_target(&mut h, hover);
            assert_move_candidate_at(&mut h, expected);
            hover_move_target(&mut h, expected);
            assert_move_candidate_at(&mut h, expected);
            assert_eq!(h.app.session.doc.to_json(), before, "hover must not alter geometry");
            assert!(h.app.session.pending_moves.is_empty());
            h.step(&json!({"click":{"world":expected}})).unwrap();
            h.frames(3);
            let frame = handles_frame(&h);
            let at = crate::move_handles::origin(&frame);
            assert!((at - Vec3::new(expected[0], expected[1], expected[2])).len() < 1e-8, "automatic face/circle marker {active}: {at:?}");
            assert!((handles_position(&h, id) - Vec3::ZERO).len() < 1e-9);
            assert!(h.app.session.pending_moves.is_empty());
        }
    }
}
#[test]
fn component_automatic_hover_infers_virtual_corner_without_edge_clicks() {
    let (mut h, id) = handles_fixture();
    h.app.run("occurrence.copy", json!({"occurrence":id,"translate":[30,30,0]})).unwrap();
    h.app.cam.distance = 160.;
    h.frames(3);
    handles_click(&mut h, "move:handles_only");
    let before = h.app.session.doc.to_json();
    hover_move_target(&mut h, [5., 10., 10.]);
    hover_move_target(&mut h, [40., 35., 10.]);
    assert_move_candidate_at(&mut h, [40., 10., 10.]);
    hover_move_target(&mut h, [40., 10., 10.]);
    assert_move_candidate_at(&mut h, [40., 10., 10.]);
    assert_eq!(h.app.session.doc.to_json(), before);
    assert!(h.app.session.pending_moves.is_empty());
    h.step(&json!({"click":{"world":[40.,10.,10.]}})).unwrap();
    h.frames(3);
    let frame = handles_frame(&h);
    assert!((crate::move_handles::origin(&frame) - Vec3::new(40., 10., 10.)).len() < 1e-8);
    assert!((handles_position(&h, id) - Vec3::ZERO).len() < 1e-9);
}
#[test]
fn component_automatic_hover_markers_can_be_disabled() {
    let (mut h, _) = handles_fixture();
    h.app.preferences.move_inference_markers = false;
    h.app.run("solid.cylinder", json!({"diameter":10,"height":20,"base":[35,35,0]})).unwrap();
    h.app.cam.distance = 160.;
    h.frames(3);
    handles_click(&mut h, "move:handles_only");
    hover_move_target(&mut h, [40., 35., 20.]);
    let handles = h.call("ui.handles", json!({"prefix":"move-snap:candidate:"}));
    assert!(handles["result"].as_array().unwrap().is_empty(), "legacy mode must not expose inferred targets");
    assert!(!crate::move_handle_snap::active(&h.ctx));
}

#[test]
fn inferred_circle_center_away_from_gizmo_commits_handles_once_without_arming_axis() {
    let (mut h, id) = handles_fixture();
    h.app.cam.distance = 250.;
    h.frames(3);
    handles_click(&mut h, "move:handles_only");
    // A circle center away from the triad remains a direct automatic origin pick.
    // The separate overlap regression proves the arrow wins when they overlap.
    let target = Vec3::new(35., 35., 20.);
    h.app.run("solid.cylinder", json!({"diameter":8,"height":20,"base":[35,35,0]})).unwrap();
    h.frames(3);
    hover_move_target(&mut h, [39., 35., 20.]);
    assert_move_candidate_at(&mut h, [target.x, target.y, target.z]);
    hover_move_target(&mut h, [target.x, target.y, target.z]);
    h.step(&json!({"click":{"world":[target.x,target.y,target.z]}})).unwrap();
    h.frames(3);
    let frame = handles_frame(&h);
    assert!((crate::move_handles::origin(&frame) - target).len() < 1e-8);
    assert!(!crate::move_handle_snap::active(&h.ctx), "one away-marker click must not arm a triad axis");
    assert!(h.app.session.pending_moves.is_empty());
    assert!((handles_position(&h, id) - Vec3::ZERO).len() < 1e-9);
}

/// A second ring reads what was dragged and turns about the world axis it shows, on top of the
/// first turn.
#[test]
fn occurrence_rings_turn_about_the_axes_they_show() {
    let mut h = Harness::new();
    let part = h.app.run("component.create", json!({"name":"Block","grounded":false})).unwrap();
    let first = part["occurrence"].as_u64().unwrap();
    h.app.run("solid.box", json!({"length":10,"width":20,"height":30})).unwrap();
    h.app.run("component.activate", json!({"component":0})).unwrap();
    h.app.cam = h.app.cam.looking_from(Vec3::new(1.0, 0.8, 0.6));
    h.app.cam.target = Vec3::ZERO;
    h.app.cam.distance = 200.;
    h.frames(3);
    open_move(&mut h, vec![first]);
    if let Some(Kind::Move { ry, .. }) = h.app.dialog.as_mut().map(|d| &mut d.kind) {
        *ry = "40 deg".into();
    }
    h.frames(3);
    let proj = crate::viewport::projection(&h.app, h.app.viewport.rect.unwrap());
    let t = crate::dialogs_move::triad(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
    let grip = crate::gizmo::ring_grip(&proj, &t, 0).unwrap();
    let [start, end] = [grip, grip + 35.].map(|a| crate::gizmo::handle_point("rx", Vec3::ZERO, a).unwrap());
    h.step(&json!({"drag":[{"world":[start.x,start.y,start.z]},{"world":[end.x,end.y,end.z]}],"steps":12})).unwrap();
    h.frames(3);
    let (_, angles) = values(&h);
    assert_eq!(angles.map(|a| a.round()), [35., 40., 0.]);
    press_ok(&mut h);
    let rotation = crate::gizmo::rotation;
    let want = crate::gizmo::mul(&rotation(Vec3::X, angles[0].to_radians()), &rotation(Vec3::Y, 40_f64.to_radians()));
    let world = h.app.session.occurrence_placement(&[first]).unwrap().world;
    let rows = [0, 1, 2].map(|r| [world[0][r], world[1][r], world[2][r]]);
    for (got, want) in rows.iter().flatten().zip(want.iter().flatten()) {
        assert!((got - want).abs() < 1e-6, "{world:?}");
    }
}

/// A ring dragged out and back to where it started leaves the occurrence where it was.
#[test]
fn an_occurrence_ring_dragged_back_to_its_start_leaves_it_there() {
    let mut h = Harness::new();
    let part = h.app.run("component.create", json!({"name":"Block","grounded":false})).unwrap();
    let first = part["occurrence"].as_u64().unwrap();
    h.app.run("solid.box", json!({"length":10,"width":20,"height":30})).unwrap();
    h.app.run("component.activate", json!({"component":0})).unwrap();
    h.app.cam = h.app.cam.looking_from(Vec3::new(1.0, 0.8, 0.6));
    h.app.cam.target = Vec3::ZERO;
    h.app.cam.distance = 200.;
    h.frames(3);
    let before = h.app.session.occurrence_placement(&[first]).unwrap().world;
    open_move(&mut h, vec![first]);

    let proj = crate::viewport::projection(&h.app, h.app.viewport.rect.unwrap());
    let t = crate::dialogs_move::triad(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
    let grip = crate::gizmo::ring_grip(&proj, &t, 0).unwrap();
    let [start, out] = [grip, grip + 20.].map(|a| crate::gizmo::handle_point("rx", Vec3::ZERO, a).unwrap());
    let drag = [start, out, start].map(|p| json!({"world": [p.x, p.y, p.z]}));
    h.step(&json!({"drag": drag, "steps": 12})).unwrap();
    h.frames(3);
    assert_eq!(values(&h).1, [0., 0., 0.]);
    press_ok(&mut h);
    let world = h.app.session.occurrence_placement(&[first]).unwrap().world;
    for (got, want) in world.iter().flatten().zip(before.iter().flatten()) {
        assert!((got - want).abs() < 1e-9, "{world:?} != {before:?}");
    }
}

/// The triad sits on the part, wherever its component's origin is: a part modelled away from
/// that origin must not be turned and moved from over there. The part turns on the spot.
#[test]
fn occurrence_triad_sits_on_the_part_and_turns_it_there() {
    let mut h = Harness::new();
    let part = h.app.run("component.create", json!({"name":"Block","grounded":false})).unwrap();
    let first = part["occurrence"].as_u64().unwrap();
    h.app.run("solid.box", json!({"length":10,"width":20,"height":30,"corner":[100,40,0]})).unwrap();
    h.app.run("component.activate", json!({"component":0})).unwrap();
    let centre = Vec3::new(105., 50., 15.);
    h.app.cam = h.app.cam.looking_from(Vec3::new(1.0, 0.8, 0.6));
    h.app.cam.target = centre;
    h.app.cam.distance = 200.;
    h.frames(3);
    open_move(&mut h, vec![first]);
    let t = crate::dialogs_move::triad(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
    assert!((t.center - centre).len() < 1e-6, "triad at {:?}, part at {centre:?}", t.center);

    let proj = crate::viewport::projection(&h.app, h.app.viewport.rect.unwrap());
    let grip = crate::gizmo::ring_grip(&proj, &t, 0).unwrap();
    let [start, end] = [grip, grip + 35.].map(|a| crate::gizmo::handle_point("rx", Vec3::ZERO, a).unwrap());
    h.step(&json!({"drag":[{"world":[start.x,start.y,start.z]},{"world":[end.x,end.y,end.z]}],"steps":12})).unwrap();
    h.frames(3);
    assert_eq!(values(&h).1.map(|a| a.round()), [35., 0., 0.]);
    press_ok(&mut h);
    let bounds = h.app.session.world_state().unwrap().bodies.first().unwrap().mesh().bounds();
    assert!((bounds.center() - centre).len() < 1e-6, "the part stays where it is: {bounds:?}");
}

#[test]
fn component_geometry_inference_state_is_reset_when_selection_changes() {
    let (mut h, first) = handles_fixture();
    let second = h.app.run("occurrence.copy", json!({"occurrence":first,"translate":[40,0,0]})).unwrap()["occurrence"].as_u64().unwrap();
    handles_click(&mut h, "move:handles_only");
    handles_click(&mut h, "move-snap:origin");
    let old = crate::move_handle_snap::active_owner(&h.ctx).expect("first component origin picker");
    assert!(crate::move_handle_snap::active(&h.ctx));
    let revision = h.app.session.revision;
    h.app.dialog.as_mut().unwrap().inputs[0].items = vec![Sel::Occurrence { path: vec![second] }];
    h.frames(3);
    assert_eq!(h.app.session.revision, revision, "selection changes require no geometry edit");
    assert!(!crate::move_handle_snap::active(&h.ctx), "a pending origin pick from another component must be discarded");
    handles_click(&mut h, "move-snap:origin");
    let new = crate::move_handle_snap::active_owner(&h.ctx).expect("second component origin picker");
    assert_ne!(old, new, "the component path must isolate its snapping state");
}

#[test]
fn inferred_marker_under_body_or_component_arrow_never_repositions_the_part() {
    for component in [false, true] {
        let mut h = crate::scenario::Harness::new();
        h.app.home.open = false;
        h.app.preferences.move_inference_markers = true;
        h.call("ui.resize", json!({"width":3072,"height":1690}));
        let part = h.app.run("component.create", json!({"name":"Overlap fixture","grounded":false})).unwrap();
        let id = part["occurrence"].as_u64().unwrap();
        h.app.run("solid.box", json!({"length":10,"width":10,"height":10,"body_name":"Body1"})).unwrap();
        h.app.run("component.activate", json!({"component":0})).unwrap();
        h.app.run("solid.box", json!({"length":10,"width":10,"height":10,"corner":[30,30,0],"body_name":"Body2"})).unwrap();
        if component {
            open_move(&mut h, vec![id]);
        } else {
            h.app.run("select.set", json!({"items":[{"type":"body","name":"Body1"}]})).unwrap();
            h.app.start("solid.move");
        }
        h.call("ui.camera", json!({"target":[30,20,10],"distance":150,"yaw":0.7,"pitch":0.5,"roll":0}));
        h.frames(4);
        handles_click(&mut h, "move:handles_only");
        handles_click(&mut h, "move_x");
        h.step(&json!({"click":{"world":[35,35,10]}})).unwrap();
        h.frames(4);
        let triad = crate::dialogs_move::triad(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
        assert!((triad.frame[0] - Vec3::Z).len() < 1e-8);
        let original_origin = triad.center;
        handles_click(&mut h, "move:handles_only");
        // Place a real reference edge's midpoint exactly beneath the drawn arrow.
        // Learn it from the edge away from the triad, retaining a valid orange
        // candidate when the pointer subsequently moves onto the arrow itself.
        let q = crate::gizmo::handle_point("x", Vec3::ZERO, 0.).unwrap();
        h.app.run("solid.box", json!({"length":2,"width":20,"height":2,"corner":[q.x,q.y-10.,q.z],"body_name":"Overlap target"})).unwrap();
        h.frames(6);
        hover_move_target(&mut h, [q.x, q.y + 8., q.z]);
        assert_move_candidate_at(&mut h, [q.x, q.y, q.z]);
        let before = h.app.session.doc.to_json();
        let pending = h.app.session.pending_moves.clone();
        assert!(crate::dialogs::apply_commands(&h.app, h.app.dialog.as_ref().unwrap()).unwrap().is_empty());
        let at = h.at(&json!({"handle":"move_x"})).unwrap();
        assert_eq!(h.call("ui.move", json!({"x":at[0],"y":at[1]}))["ok"], true);
        h.frames(12);
        assert_eq!(h.call("ui.click", json!({"x":at[0],"y":at[1]}))["ok"], true);
        h.frames(12);
        assert!(
            crate::dialogs::apply_commands(&h.app, h.app.dialog.as_ref().unwrap()).unwrap().is_empty(),
            "arrow click moved component={component}"
        );
        let triad = crate::dialogs_move::triad(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
        assert!((triad.center - original_origin).len() < 1e-8);
        assert_eq!(h.app.session.doc.to_json(), before);
        assert_eq!(h.app.session.pending_moves, pending);
        assert!(h.at(&json!({"handle":"move-snap:cancel"})).is_ok(), "arrow still arms geometry alignment");
        // Armed axis targeting away from the triad still works, without a jump.
        h.step(&json!({"click":{"world":[35,35,10]}})).unwrap();
        h.frames(4);
        assert!(crate::dialogs::apply_commands(&h.app, h.app.dialog.as_ref().unwrap()).unwrap().is_empty());
        handles_click(&mut h, "move_x");
        h.step(&json!({"text":"7 mm"})).unwrap();
        h.frames(3);
        let commands = crate::dialogs::apply_commands(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
        assert!(!commands.is_empty(), "floating axis value still builds a move");
        let mut preview = h.app.session.scratch();
        for (command, params) in commands {
            preview.execute(&command, &params).unwrap();
        }
        let measured = preview.execute("inspect.measure", &json!({"body":"Body1"})).unwrap();
        let body = measured["bodies"].as_array().unwrap().iter().find(|b| b["name"] == "Body1").unwrap();
        let com = body["center_of_mass"].as_array().unwrap();
        for (actual, expected) in com.iter().zip([5., 5., 12.]) {
            assert!((actual.as_f64().unwrap() - expected).abs() < 1e-6, "aligned floating value moves 7 mm only along world Z: {com:?}");
        }
        // Ordinary inferred origin markers away from the handles remain clickable.
        handles_click(&mut h, "dialog:cancel");
        if component {
            open_move(&mut h, vec![id]);
        } else {
            h.app.run("select.set", json!({"items":[{"type":"body","name":"Body1"}]})).unwrap();
            h.app.start("solid.move");
        }
        if let Kind::Move { x, y, z, .. } = &mut h.app.dialog.as_mut().unwrap().kind {
            for v in [x, y, z] {
                *v = "0 mm".into();
            }
        }
        h.frames(3);
        handles_click(&mut h, "move:handles_only");
        hover_move_target(&mut h, [30., 35., 10.]);
        assert_move_candidate_at(&mut h, [30., 35., 10.]);
        h.step(&json!({"click":{"world":[30,35,10]}})).unwrap();
        h.frames(4);
        let triad = crate::dialogs_move::triad(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
        assert!((triad.center - Vec3::new(30., 35., 10.)).len() < 1e-8);
        assert_eq!(h.app.session.doc.to_json(), before);
        assert_eq!(h.app.session.pending_moves, pending);
    }
}
