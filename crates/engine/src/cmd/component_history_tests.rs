// Per-component History hiding (#10393) through the same commands the Browser menu runs.
use crate::Session;
use solidcraft_derive::json;

#[test]
fn hide_and_show_history_mark_the_component_flag_and_undo() {
    let mut s = Session::default();
    s.execute("component.create", &json!({ "name": "Copy" })).unwrap();
    s.execute("component.activate", &json!({ "component": "root" })).unwrap();
    assert_eq!(s.execute("component.hide_history", &json!({ "component": "Copy" })).unwrap()["history_hidden"], json!(true));
    assert!(s.doc.components.iter().find(|c| c.name == "Copy").unwrap().history_hidden);
    assert_eq!(s.execute("component.show_history", &json!({ "component": "Copy" })).unwrap()["history_hidden"], json!(false));
    assert!(!s.doc.components.iter().find(|c| c.name == "Copy").unwrap().history_hidden);
    // Undo of the show puts the flag back; undo of the hide takes it away.
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(s.doc.components.iter().find(|c| c.name == "Copy").unwrap().history_hidden);
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(!s.doc.components.iter().find(|c| c.name == "Copy").unwrap().history_hidden);
}

#[test]
fn hide_history_needs_a_real_component_and_survives_a_save_round_trip() {
    let mut s = Session::default();
    s.execute("component.create", &json!({ "name": "Copy" })).unwrap();
    assert!(s.execute("component.hide_history", &json!({ "component": "root" })).is_err());
    s.execute("component.hide_history", &json!({ "component": "Copy" })).unwrap();
    // The flag rides in the design JSON and comes back on read.
    let json = s.doc.to_json();
    let read = solidcraft_doc::Document::from_json(&json).unwrap();
    assert!(read.components.iter().find(|c| c.name == "Copy").unwrap().history_hidden);
    // A design without the flag reads as shown, as always.
    let plain = solidcraft_doc::Document::from_json(&Session::default().doc.to_json()).unwrap();
    assert!(!plain.components.iter().any(|c| c.history_hidden));
}

#[test]
fn scoped_capture_preserves_other_pending_moves_and_native_expression_records() {
    let mut s = Session::default();
    let a = s.execute("component.create", &json!({"name":"Selected","grounded":false})).unwrap()["occurrence"].as_u64().unwrap();
    s.execute("component.activate", &json!({"component":"root"})).unwrap();
    let b = s.execute("component.create", &json!({"name":"Other","grounded":false})).unwrap()["occurrence"].as_u64().unwrap();
    s.execute("component.activate", &json!({"component":"root"})).unwrap();
    s.execute("parameters.add", &json!({"name":"gap","expression":"7 mm"})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":b,"translate":[3,0,0],"capture":false})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":a,"translate":["gap",0,0],"capture":false})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":a,"matrix":[[0.,-1.,0.,0.],[1.,0.,0.,0.],[0.,0.,1.,2.]],"capture":false})).unwrap();
    let selected = s.uncaptured_moves()[&a];
    let other = s.uncaptured_moves()[&b];
    let count = s.doc.features.len();
    let result = s.execute("component.capture_position", &json!({"occurrences":[a]})).unwrap();
    assert_eq!(result["captured"], json!(1));
    assert_eq!(result["joints"], json!(0));
    assert!(!s.pending_moves.contains_key(&a));
    assert_eq!(s.pending_moves[&b], other);
    assert_eq!(s.doc.occurrences.iter().find(|o| o.id == a).unwrap().transform, selected);
    let solidcraft_doc::FeatureKind::CapturePosition { moves, joints } = &s.doc.features.last().unwrap().kind else { panic!("capture") };
    assert!(joints.is_empty());
    assert!(moves.iter().all(|m| m.occurrence == a));
    assert!(moves.iter().any(|m| m.translate.iter().any(|e| e.as_ref() == "gap")), "native expression must survive a chained matrix");
    let read = solidcraft_doc::Document::from_json(&s.doc.to_json()).unwrap();
    assert_eq!(read.features.len(), count + 1);
    assert!(
        matches!(&read.features.last().unwrap().kind,solidcraft_doc::FeatureKind::CapturePosition{moves,..} if moves.iter().all(|m|m.occurrence==a))
    );
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.pending_moves[&a], selected);
    assert_eq!(s.pending_moves[&b], other);
    assert_eq!(s.doc.features.len(), count);
    let before = s.doc.to_json();
    for invalid in [json!({"occurrences":[]}), json!({"occurrences":[a,a]}), json!({"occurrences":[999999]}), json!({"occurrences":[a],"moves":[]})] {
        assert!(s.execute("component.capture_position", &invalid).is_err(), "{invalid}");
        assert_eq!(s.doc.to_json(), before);
        assert_eq!(s.pending_moves[&a], selected);
        assert_eq!(s.pending_moves[&b], other);
    }
}

#[test]
fn scoped_child_capture_keeps_pending_parent_and_world_expression_intent() {
    let mut s = Session::default();
    let parent = s.execute("component.create", &json!({"name":"Parent","grounded":false})).unwrap();
    let component = parent["component"].as_u64().unwrap();
    let parent = parent["occurrence"].as_u64().unwrap();
    let child = s.execute("component.create", &json!({"name":"Child","parent":component,"grounded":false})).unwrap()["occurrence"].as_u64().unwrap();
    s.execute("component.activate", &json!({"component":"root"})).unwrap();
    s.execute("parameters.add", &json!({"name":"gap","expression":"7 mm"})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":parent,"axis":[0,0,1],"angle":"90 deg","capture":false})).unwrap();
    let path = [parent, child];
    s.execute("occurrence.move", &json!({"occurrence":child,"path":path,"space":"world","translate":["gap",0,0],"capture":false})).unwrap();
    let before = s.occurrence_placement(&path).unwrap().world;
    let parent_pending = s.pending_moves[&parent];
    let child_pending = s.pending_moves[&child];
    s.execute("component.capture_position", &json!({"occurrences":[child]})).unwrap();
    assert_eq!(s.pending_moves[&parent], parent_pending, "an unselected parent remains pending");
    let after = s.occurrence_placement(&path).unwrap().world;
    for (a, b) in before.iter().flatten().zip(after.iter().flatten()) {
        assert!((a - b).abs() < 1e-6, "world pose changed: {before:?} to {after:?}");
    }
    let feature = s.doc.features.last().unwrap();
    let solidcraft_doc::FeatureKind::CapturePosition { moves, .. } = &feature.kind else { panic!("capture") };
    assert!(moves.iter().all(|m| m.occurrence == child));
    assert!(serde_json::to_string(moves).unwrap().contains("gap"), "scoped capture must retain the selected world-move expression");
    let reopened = solidcraft_doc::Document::from_json(&s.doc.to_json()).unwrap();
    assert_eq!(reopened.feature(feature.id).unwrap().kind, feature.kind, "reopening preserves the native capture record");
    s.execute("parameters.change", &json!({"name":"gap","expression":"9 mm"})).unwrap();
    let changed = s.occurrence_placement(&path).unwrap().world;
    assert!((changed[3][0] - before[3][0] - 2.).abs() < 1e-6, "world-X expression changed its meaning with pending parent: {changed:?}");
    assert!((changed[3][1] - before[3][1]).abs() < 1e-6);
    assert_eq!(s.pending_moves[&parent], parent_pending);
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.pending_moves[&parent], parent_pending);
    assert_eq!(s.pending_moves[&child], child_pending);
}

#[test]
fn scoped_world_capture_refuses_mixed_pending_ancestor_frames_atomically() {
    let mut s = Session::default();
    let grandparent = s.execute("component.create", &json!({"name":"Grandparent","grounded":false})).unwrap();
    let grandparent_component = grandparent["component"].as_u64().unwrap();
    let grandparent = grandparent["occurrence"].as_u64().unwrap();
    let parent = s.execute("component.create", &json!({"name":"Parent","parent":grandparent_component,"grounded":false})).unwrap();
    let parent_component = parent["component"].as_u64().unwrap();
    let parent = parent["occurrence"].as_u64().unwrap();
    let child =
        s.execute("component.create", &json!({"name":"Child","parent":parent_component,"grounded":false})).unwrap()["occurrence"].as_u64().unwrap();
    s.execute("component.activate", &json!({"component":"root"})).unwrap();
    s.execute("parameters.add", &json!({"name":"turn","expression":"30 deg"})).unwrap();
    s.execute("parameters.add", &json!({"name":"gap","expression":"7 mm"})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":grandparent,"axis":[0,0,1],"angle":"90 deg","capture":false})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":parent,"axis":[0,0,1],"angle":"turn","capture":false})).unwrap();
    let path = [grandparent, parent, child];
    s.execute("occurrence.move", &json!({"occurrence":child,"path":path,"space":"world","translate":["gap",0,0],"capture":false})).unwrap();
    let before = s.doc.to_json();
    let pending = s.pending_moves.clone();
    let records = s.pending_move_records.clone();
    let undo = s.undo.len();
    let placements = s.doc.placements().len();
    let world = s.occurrence_placement(&path).unwrap().world;
    let error = s.execute("component.capture_position", &json!({"occurrences":[parent,child]})).unwrap_err().to_string();
    assert!(error.contains("capture all positions") && error.contains("ancestors first"), "{error}");
    assert_eq!(s.doc.to_json(), before);
    assert_eq!(s.pending_moves, pending);
    assert_eq!(s.pending_move_records, records);
    assert_eq!(s.undo.len(), undo);
    assert_eq!(s.doc.placements().len(), placements);
    assert_eq!(s.occurrence_placement(&path).unwrap().world, world);
    // The established Capture All path supports the complete hierarchy and keeps
    // both the selected child's distance and its parent's angle expressions.
    s.execute("component.capture_position", &json!({})).unwrap();
    assert!(s.pending_moves.is_empty());
    let captured = serde_json::to_string(&s.doc.features.last().unwrap().kind).unwrap();
    assert!(captured.contains("gap") && captured.contains("turn"));
    let after = s.occurrence_placement(&path).unwrap().world;
    assert!(world.iter().flatten().zip(after.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-6));
    // A numeric-only mixed move still has the established safe numeric fallback.
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("component.revert_position", &json!({})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":grandparent,"axis":[0,0,1],"angle":"90 deg","capture":false})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":parent,"axis":[0,0,1],"angle":"30 deg","capture":false})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":child,"path":path,"space":"world","translate":[7,0,0],"capture":false})).unwrap();
    let numeric_world = s.occurrence_placement(&path).unwrap().world;
    let grandparent_pending = s.pending_moves[&grandparent];
    s.execute("component.capture_position", &json!({"occurrences":[parent,child]})).unwrap();
    assert_eq!(s.pending_moves[&grandparent], grandparent_pending);
    let after = s.occurrence_placement(&path).unwrap().world;
    assert!(numeric_world.iter().flatten().zip(after.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-6));
}

#[test]
fn scoped_parent_frame_expansion_limit_is_checked_before_any_mutation() {
    let mut s = Session::default();
    let parent = s.execute("component.create", &json!({"name":"Parent","grounded":false})).unwrap();
    let component = parent["component"].as_u64().unwrap();
    let parent = parent["occurrence"].as_u64().unwrap();
    let child = s.execute("component.create", &json!({"name":"Child","parent":component,"grounded":false})).unwrap()["occurrence"].as_u64().unwrap();
    s.execute("component.activate", &json!({"component":"root"})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":parent,"axis":[0,0,1],"angle":"90 deg","capture":false})).unwrap();
    s.execute("parameters.add", &json!({"name":"gap","expression":"7 mm"})).unwrap();
    s.execute("occurrence.move", &json!({"occurrence":child,"path":[parent,child],"space":"world","translate":["gap",0,0],"capture":false})).unwrap();
    // Native sessions normally cap records sooner. A hostile internal batch must
    // still respect the document's expanded move limit without partial capture.
    let record = s.pending_move_records.last().unwrap().clone();
    s.pending_move_records.extend(std::iter::repeat_n(record, solidcraft_doc::MAX_PLACEMENTS / 3));
    let before = s.doc.to_json();
    let pending = s.pending_moves.clone();
    let records = s.pending_move_records.clone();
    let undo = s.undo.len();
    let world = s.occurrence_placement(&[parent, child]).unwrap().world;
    let error = s.execute("component.capture_position", &json!({"occurrences":[child]})).unwrap_err().to_string();
    assert!(error.contains("too many captured occurrence moves"), "{error}");
    assert_eq!(s.doc.to_json(), before);
    assert_eq!(s.pending_moves, pending);
    assert_eq!(s.pending_move_records, records);
    assert_eq!(s.undo.len(), undo);
    assert_eq!(s.occurrence_placement(&[parent, child]).unwrap().world, world);
}
