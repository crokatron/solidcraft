//! Recover a single native NX block with three source-bound length expressions.
//! The codec derives its placement from the saved solid. Keep that distinction
//! visible and refuse an ambiguous frame or an incomplete feature history.

use cadmpeg_ir::features::{BodySelection, BooleanOp, Feature, FeatureDefinition, FeatureOperation, FeatureTreeNodeRole, ParameterValue};
use solidcraft_doc::{Document, FeatureKind, Operation};
use solidcraft_geom::Vec3Geom;
use solidcraft_kernel::api::record::Vec3;

use super::NativeDesign;

pub(super) fn read(name: &str, bytes: &[u8]) -> Result<NativeDesign, String> {
    let (_, decoded) = solidcraft_cadmpeg::staged::decode(name, "prt", bytes, &["nx"], super::cadmpeg_limit())?;
    rebuild(name, decoded.ir())
}

pub(super) fn rebuild(name: &str, ir: &cadmpeg_ir::CadIr) -> Result<NativeDesign, String> {
    let model = &ir.model;
    let [body] = model.bodies.as_slice() else {
        return Err("NX editable import currently requires a single block body".into());
    };
    let equations = |f: &Feature| {
        matches!(f.evaluation.definition(), FeatureDefinition::Operation(FeatureOperation::TreeNode { role: FeatureTreeNodeRole::Equations, .. }))
            && f.source_tag.as_deref() == Some("hostglobalvariables")
            && f.evaluation.outputs().is_empty()
    };
    // The decoder retracts a new-body block from its provisional input once
    // it identifies the native writer. An empty scaffold has no geometry.
    let empty_input = |f: &Feature| {
        f.id.as_str() == "nx:feature-history:feature#initial-bodies"
            && f.source_tag.is_none()
            && f.native_ref.is_none()
            && f.evaluation.outputs().is_empty()
            && f.dependencies.is_empty()
            && matches!(f.evaluation.definition(), FeatureDefinition::Operation(FeatureOperation::BaseFeature {
                bodies: BodySelection::Resolved { bodies, native } }) if bodies.is_empty() && native == "nx:segment-body-bindings")
    };
    if model.features.len() > 3 {
        return Err("NX history contains additional operations that SolidCraft cannot yet replay".into());
    }
    let mut operations = model.features.iter().filter(|f| !equations(f) && !empty_input(f));
    let feature = operations.next().ok_or("NX file has no decoded construction feature")?;
    if operations.next().is_some() {
        return Err("NX history contains additional operations that SolidCraft cannot yet replay".into());
    }
    if feature.source_tag.as_deref() != Some("BLOCK")
        || feature.evaluation.outputs().as_slice() != std::slice::from_ref(&body.id)
        || feature.suppressed == Some(true)
        || body.transform.is_some_and(|t| t != cadmpeg_ir::transform::Transform::identity())
        || !model.sketches.is_empty()
        || !model.occurrences.is_empty()
        || feature.dependencies.iter().any(|id| !model.features.iter().any(|f| &f.id == id && equations(f)))
    {
        return Err("NX block has unresolved placement, dependencies or output ownership".into());
    }
    let FeatureDefinition::Operation(FeatureOperation::Block { dimensions: Some(dimensions), placement: Some(placement), op: BooleanOp::NewBody }) =
        feature.evaluation.definition()
    else {
        return Err("NX editable import needs a fully defined new-body Block with three driving dimensions".into());
    };
    let sizes = dimensions.map(|d| d.get());
    let linear_tolerance = ir.tolerances.linear.get();
    if (sizes[0] - sizes[1]).abs() <= linear_tolerance
        || (sizes[0] - sizes[2]).abs() <= linear_tolerance
        || (sizes[1] - sizes[2]).abs() <= linear_tolerance
    {
        return Err("NX block has equal dimensions, so their axis mapping is ambiguous".into());
    }
    let rows = placement.rows();
    for (axis, row) in rows.iter().take(3).enumerate() {
        for (column, value) in row.iter().take(3).enumerate() {
            if (value - if axis == column { 1.0 } else { 0.0 }).abs() > 1e-10 {
                return Err("NX editable block is rotated relative to the part axes".into());
            }
        }
    }
    if model.parameters.len() != 3 {
        return Err("NX block requires exactly three mapped millimetre length expressions".into());
    }
    let group = feature.source_properties.get("block_dimensions").ok_or("NX block has no dimension records")?;
    let mut doc = Document::new(name);
    let mut names = Vec::with_capacity(3);
    for (axis, size) in sizes.into_iter().enumerate() {
        let key = |prefix| format!("{prefix}.{axis}");
        let decl = feature.source_properties.get(key("block_dimension_declaration").as_str()).ok_or("NX block dimension has no declaration")?;
        let expr = feature.source_properties.get(key("block_dimension_expression").as_str()).ok_or("NX block dimension has no source expression")?;
        let mut mapped = model.parameters.iter().filter(|p| {
            p.native_ref.as_ref() == Some(expr)
                && p.properties.get("declaration") == Some(decl)
                && p.properties.get(key("block_dimension").as_str()) == Some(group)
                && p.properties.iter().any(|(k, v)| k.as_str().starts_with("consumer.") && v == feature.id.as_str())
        });
        let p = mapped.next().ok_or("NX block dimension has no matching source parameter")?;
        if mapped.next().is_some()
            || names.contains(&p.name)
            || !p.dependencies.is_empty()
            || p.properties.get("unit").map(String::as_str) != Some("millimeter")
            || !matches!(p.value, Some(ParameterValue::Length(length)) if length.get() == size)
            || p.expression.trim().parse::<f64>().ok() != Some(size)
        {
            return Err("NX block dimension is ambiguous or has an unsupported formula or unit".into());
        }
        doc.set_param(&p.name, p.expression.trim(), Some("mm"), None).map_err(|e| e.to_string())?;
        names.push(p.name.clone());
    }
    let [length, width, height]: [String; 3] = names.try_into().map_err(|_| "NX block needs three dimensions")?;
    doc.add_feature(
        FeatureKind::Box {
            corner: solidcraft_doc::point_expr(Vec3::new(rows[0][3], rows[1][3], rows[2][3])),
            length: length.into(),
            width: width.into(),
            height: height.into(),
            operation: Operation::NewBody,
            centred: false,
            turn: None,
        },
        feature.name.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    Ok(NativeDesign {
        doc,
        warnings: vec![
            "The three NX block dimensions are editable. The fixed corner and positive axis directions were reconstructed from the saved solid."
                .into(),
        ],
    })
}

/// Every saved face must be planar, each edge straight, and all eight corners
/// pair one-to-one. The caller also checks volume, centroid and world bounds.
pub(super) fn check_box(rebuilt: &[solidcraft_kernel::Body], saved: &[solidcraft_kernel::Body]) -> Result<(), String> {
    let ([block], [source]) = (rebuilt, saved) else { return Err("NX block has a different body count".into()) };
    if source.shell_count() != 1
        || source.face_count() != 6
        || source.edge_count() != 12
        || source.vertex_count() != 8
        || (0..6).any(|f| source.face_plane(f).is_none())
        || (0..12).any(|e| !source.edge_curve(e).is_some_and(|c| matches!(c.kind(), solidcraft_kernel::EdgeCurveKind::Line)))
    {
        return Err("NX saved topology differs from a six-plane, straight-edged block".into());
    }
    let mut used = [false; 8];
    for vertex in 0..8 {
        let p = block.vertex_point(vertex).ok_or("Rebuilt NX block has a missing corner")?;
        let mut hits = (0..8).filter(|&v| !used[v] && source.vertex_point(v).is_some_and(|q| (p - q).len() <= 1e-7));
        let hit = hits.next().ok_or("Rebuilt NX block corner differs from the saved solid")?;
        if hits.next().is_some() {
            return Err("NX block corner correspondence is ambiguous".into());
        }
        used[hit] = true;
    }
    Ok(())
}
