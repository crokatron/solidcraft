//! Fork spatial constraints saved with the legacy `kind`, `a`, `b` representation are
//! read into the native spatial constraint representation. New saves use the native
//! representation and keep driving dimensions and fixed points. Earlier designs with
//! no spatial constraints still default to an empty collection. Readers that predate
//! this bridge warn about the newer design format and retain unknown saved fields.

use serde_json::{Value, json};

fn invalid(message: &str) -> crate::DocError {
    crate::DocError::Invalid(format!("legacy 3D constraint: {message}"))
}

/// Upgrade the fork's constraints before Sketch is deserialized. Wires supply the
/// fit-point neighbourhood needed to preserve spline/arc endpoint tangency.
pub fn step(value: &mut Value) -> crate::Result<()> {
    visit(value, 0)
}

fn visit(value: &mut Value, depth: usize) -> crate::Result<()> {
    if depth > 128 {
        return Err(invalid("document nesting is too deep"));
    }
    match value {
        Value::Object(object) => {
            if let Some(Value::Array(constraints)) = object.get("wire_constraints")
                && constraints.iter().any(|c| c.get("kind").is_some())
            {
                let wires = object.get("wires").and_then(Value::as_array).ok_or_else(|| invalid("missing spatial curves"))?;
                let converted = constraints.iter().map(|c| convert(c, wires)).collect::<crate::Result<Vec<_>>>()?;
                object.insert("wire_constraints".into(), Value::Array(converted));
            }
            for child in object.values_mut() {
                visit(child, depth + 1)?;
            }
        }
        Value::Array(array) => {
            for child in array {
                visit(child, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn tangent_operand(point: &Value, wires: &[Value]) -> crate::Result<(Vec<Value>, bool, usize)> {
    let name = point.get("wire").and_then(Value::as_str).ok_or_else(|| invalid("missing tangent curve id"))?;
    let index =
        point.get("index").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).ok_or_else(|| invalid("invalid tangent endpoint"))?;
    let wire = wires.iter().find(|w| w.get("id").and_then(Value::as_str) == Some(name)).ok_or_else(|| invalid("tangent curve is missing"))?;
    let count = wire.get("fit").and_then(Value::as_array).map(Vec::len).ok_or_else(|| invalid("tangent fit points are missing"))?;
    let last = count.checked_sub(1).filter(|last| *last > 0).ok_or_else(|| invalid("tangent curve needs at least two fit points"))?;
    if index != 0 && index != last {
        return Err(invalid("tangency must name an endpoint"));
    }
    let arc = wire.get("arc").is_some_and(|v| !v.is_null());
    if arc {
        if count != 3 {
            return Err(invalid("a tangent arc must have three fit points"));
        }
        Ok(((0..3).map(|index| json!({"wire":name,"index":index})).collect(), true, index))
    } else {
        let near = if index == 0 { 1 } else { last - 1 };
        Ok((vec![point.clone(), json!({"wire":name,"index":near})], false, 0))
    }
}

fn convert(constraint: &Value, wires: &[Value]) -> crate::Result<Value> {
    let Some(kind) = constraint.get("kind").and_then(Value::as_str) else { return Ok(constraint.clone()) };
    if constraint.get("type").is_some() {
        return Err(invalid("both legacy and native constraint tags are present"));
    }
    let mut output = constraint.as_object().cloned().ok_or_else(|| invalid("constraint is not an object"))?;
    let a = output.get("a").cloned().ok_or_else(|| invalid("missing first fit point"))?;
    let b = output.get("b").cloned().ok_or_else(|| invalid("missing second fit point"))?;
    let wire_name =
        |p: &Value| -> crate::Result<String> { p.get("wire").and_then(Value::as_str).map(str::to_owned).ok_or_else(|| invalid("missing curve id")) };
    output.remove("kind");
    match kind {
        "coincident" | "distance" => {
            output.insert("type".into(), json!(kind));
        }
        "delta_x" | "delta_y" | "delta_z" => {
            let value = output.get("value").and_then(Value::as_f64).filter(|v| v.is_finite()).ok_or_else(|| invalid("invalid axis distance"))?;
            output.insert("type".into(), json!("axis_distance"));
            output.insert("axis".into(), json!(kind.trim_start_matches("delta_")));
            output.insert("reversed".into(), json!(value < 0.));
            output.insert("value".into(), json!(value.abs()));
        }
        "radius" => {
            output.insert("type".into(), json!("radius"));
            output.insert("arc".into(), json!(wire_name(&a)?));
            output.remove("a");
            output.remove("b");
        }
        "angle" => {
            output.insert("type".into(), json!("angle"));
            output.insert("a".into(), json!(wire_name(&a)?));
            output.insert("b".into(), json!(wire_name(&b)?));
            output.insert("a_reversed".into(), json!(false));
            output.insert("b_reversed".into(), json!(false));
        }
        "fix" => {
            let at = output.remove("target").filter(|v| !v.is_null()).ok_or_else(|| invalid("fixed point target is missing"))?;
            output.insert("type".into(), json!("fix"));
            output.insert("p".into(), a);
            output.insert("at".into(), at);
            output.remove("a");
            output.remove("b");
        }
        "tangent" => {
            let (aa, a_arc, a_end) = tangent_operand(&a, wires)?;
            let (bb, b_arc, b_end) = tangent_operand(&b, wires)?;
            output.insert("type".into(), json!("curve_tangent"));
            output.insert("a".into(), json!(aa));
            output.insert("b".into(), json!(bb));
            output.insert("a_arc".into(), json!(a_arc));
            output.insert("b_arc".into(), json!(b_arc));
            output.insert("a_end".into(), json!(a_end));
            output.insert("b_end".into(), json!(b_end));
            output.entry("same_direction").or_insert(json!(false));
        }
        _ => return Err(invalid("unsupported relation; the saved constraint was not discarded")),
    }
    output.remove("target");
    Ok(Value::Object(output))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_old_fork_document_keeps_driving_distance_and_fixed_point() {
        let original = r#"{"features":[{"id":1,"name":"Sketch1","plane":{"name":"XY","type":"origin"},"sketch":{"constraints":[],"counters":{"k3":2,"w":1},"curves":[],"points":[{"fixed":true,"id":"origin","pos":[0.0,0.0]}],"view":{"three_d":true},"wire_constraints":[{"a":{"index":0,"wire":"w1"},"b":{"index":0,"wire":"w1"},"id":"k31","kind":"fix","same_direction":false,"target":[0.0,0.0,0.0]},{"a":{"index":0,"wire":"w1"},"b":{"index":1,"wire":"w1"},"id":"k32","kind":"distance","same_direction":false,"value":13.0}],"wires":[{"fit":[[0.0,0.0,0.0],[3.0,4.0,12.0]],"id":"w1","pts":[[0.0,0.0,0.0],[3.0,4.0,12.0]],"space":"component"}]},"suppressed":false,"type":"sketch"}],"format":"solidcraft/55","format_pending":["bounded-scan-surface-recipes","linked-scan-meshes","scan-mirror-plane-definitions","spatial-sketch-constraints","spatial-sketch-dimensions","textured-mesh"],"name":"legacy-spatial","next_component_color_index":0,"next_id":2,"params":[],"units":"mm"}"#;
        let doc = crate::format::read(original).unwrap();
        let crate::FeatureKind::Sketch { sketch, .. } = &doc.features[0].kind else { panic!("fixture sketch missing") };
        let mut sketch = sketch.clone();
        assert_eq!(sketch.wire_constraints.len(), 2);
        assert!(matches!(sketch.wire_constraints[1].kind, solidcraft_sketch::WireConstraintKind::Distance { value: 13., .. }));
        let report = sketch.solve_wires(None);
        assert!(report.ok, "{report:?}");
        assert_eq!(report.dof, 2);
        let saved = doc.to_json();
        let saved_value: Value = serde_json::from_str(&saved).unwrap();
        let constraints = saved_value["features"][0]["sketch"]["wire_constraints"].as_array().unwrap();
        assert_eq!(constraints.len(), 2);
        assert_eq!(constraints[0]["type"], "fix");
        assert_eq!(constraints[0]["p"], json!({"wire":"w1","index":0}));
        assert_eq!(constraints[0]["at"], json!([0., 0., 0.]));
        assert_eq!(constraints[1]["type"], "distance");
        assert_eq!(constraints[1]["value"], 13.);
        assert!(constraints.iter().all(|constraint| constraint.get("kind").is_none()), "new saves use only the native constraint schema");
        let reopened = crate::format::read(&saved).unwrap();
        assert_eq!(saved, reopened.to_json());
    }
    #[test]
    fn every_legacy_relation_is_translated_without_losing_orientation() {
        let wires = json!([{"id":"line","fit":[[0,0,0],[1,0,0]]},{"id":"arc","arc":{},"fit":[[0,0,0],[1,1,0],[2,0,0]]}]);
        let wires = wires.as_array().unwrap();
        for kind in ["coincident", "tangent", "distance", "delta_x", "delta_y", "delta_z", "radius", "angle", "fix"] {
            let old = json!({"id":"k7","kind":kind,"a":{"wire":"line","index":1},"b":{"wire":"arc","index":2},"value":-3.,"target":[1.,2.,3.],"same_direction":true});
            let converted = convert(&old, wires).unwrap();
            let native: solidcraft_sketch::WireConstraint = serde_json::from_value(converted.clone()).unwrap();
            assert_eq!(native.id, "k7");
            if kind.starts_with("delta_") {
                assert_eq!(converted["reversed"], true);
                assert_eq!(converted["value"], 3.);
            }
            if kind == "tangent" {
                assert_eq!(converted["a_end"], 0);
                assert_eq!(converted["b_end"], 2);
                assert_eq!(converted["same_direction"], true);
            }
        }
        assert!(convert(&json!({"kind":"unknown","a":{},"b":{}}), wires).is_err());
    }
}
