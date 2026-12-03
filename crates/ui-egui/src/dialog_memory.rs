//! Versioned, explicit reusable dialog settings. Geometry and document references never enter this record.
use crate::{
    SolveApp,
    dialogs::{Dialog, Kind},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use solidcraft_engine::doc::{Document, expr::Kind as Unit};

pub(crate) struct Fields<'a> {
    source: Option<&'a Value>,
    values: Map<String, Value>,
    doc: &'a Document,
}
impl Fields<'_> {
    pub(crate) fn restoring(&self) -> bool {
        self.source.is_some()
    }
    pub(crate) fn field<T: Serialize + DeserializeOwned>(&mut self, key: &str, value: &mut T) {
        if let Some(source) = self.source {
            if let Some(v) = source.get(key).filter(|v| bounded(v, 0))
                && let Ok(next) = serde_json::from_value(v.clone())
            {
                *value = next;
            }
        } else if let Ok(mut v) = serde_json::to_value(value) {
            freeze(self.doc, key, &mut v);
            if bounded(&v, 0) {
                self.values.insert(key.into(), v);
            }
        }
    }
    /// Closed typed choices are enum values, never document expressions whose
    /// names may happen to match a choice such as `distance`.
    pub(crate) fn choice<T: Serialize + DeserializeOwned>(&mut self, key: &str, value: &mut T) {
        if self.source.is_some() {
            self.field(key, value);
        } else if let Ok(v) = serde_json::to_value(value)
            && bounded(&v, 0)
        {
            self.values.insert(key.into(), v);
        }
    }
    fn word(&mut self, key: &str, value: &mut String, allowed: &[&str]) {
        if let Some(source) = self.source {
            if let Some(next) = source.get(key).and_then(Value::as_str).filter(|v| allowed.contains(v)) {
                *value = next.into();
            }
        } else if allowed.contains(&value.as_str()) {
            self.values.insert(key.into(), json!(value));
        }
    }
    pub(crate) fn length(&mut self, key: &str, value: &mut String) {
        if self.source.is_some() {
            self.field(key, value);
        } else {
            let portable = if value.trim().is_empty() {
                json!("")
            } else {
                crate::length_input::eval(self.doc, value, Unit::Length).ok().map(|mm| json!(format!("{mm} mm"))).unwrap_or(Value::Null)
            };
            self.values.insert(key.into(), portable);
        }
    }
    pub(crate) fn angle(&mut self, key: &str, value: &mut String) {
        if self.source.is_some() {
            self.field(key, value);
        } else {
            let mut v = json!(value);
            freeze(self.doc, "angle", &mut v);
            if bounded(&v, 0) {
                self.values.insert(key.into(), v);
            }
        }
    }
    /// Spacing lists contain expressions separated by semicolons. Detach every evaluated
    /// length from document parameters before retaining it for another design.
    fn lengths(&mut self, key: &str, value: &mut String) {
        if let Some(source) = self.source {
            if let Some(text) = source.get(key).and_then(Value::as_str).filter(|text| text.len() <= 4096) {
                *value = text.to_owned();
            }
        } else if value.trim().is_empty() {
            self.values.insert(key.into(), json!(""));
        } else {
            let values: Option<Vec<_>> =
                value.split(';').map(|text| self.doc.eval(text.trim(), Unit::Length).ok().map(|mm| format!("{mm} mm"))).collect();
            if let Some(values) = values {
                self.values.insert(key.into(), json!(values.join("; ")));
            }
        }
    }
    pub(crate) fn index(&mut self, key: &str, value: &mut usize, max: usize) {
        if let Some(source) = self.source {
            if let Some(v) = source.get(key).and_then(Value::as_u64).filter(|v| *v <= max as u64) {
                *value = v as usize;
            }
        } else {
            self.values.insert(key.into(), json!(value));
        }
    }
}
fn bounded(v: &Value, depth: usize) -> bool {
    if depth > 6 {
        return false;
    }
    match v {
        Value::String(s) => s.len() <= 4096,
        Value::Array(a) => a.len() <= 128 && a.iter().all(|v| bounded(v, depth + 1)),
        Value::Object(o) => o.len() <= 128 && o.values().all(|v| bounded(v, depth + 1)),
        _ => true,
    }
}
fn freeze(doc: &Document, key: &str, v: &mut Value) {
    match v {
        Value::String(s) if !s.trim().is_empty() => {
            let unit = if key.contains("angle") || key.ends_with("taper") || key.ends_with("twist") || ["rx", "ry", "rz"].contains(&key) {
                Unit::Angle
            } else {
                Unit::Unitless
            };
            let detached = Document::default();
            // Unitful literals remain portable and preserve the user's spelling.
            if detached.eval(s, unit).is_ok() || detached.eval(s, Unit::Length).is_ok() {
                return;
            }
            if let Ok(number) = doc.eval(s, unit) {
                *s = if unit == Unit::Angle { format!("{} deg", number.to_degrees()) } else { number.to_string() };
            } else if let Ok(number) = doc.eval(s, Unit::Length) {
                *s = format!("{number} mm");
            } else if ![
                "designation",
                "series",
                "class",
                "distance",
                "distance1",
                "distance2",
                "thread",
                "hole.thread",
                "form",
                "hand",
                "hole.hand",
                "tip",
                "steep_flank",
                "continuity",
                "alignment",
                "alignment2",
                "type",
                "direction",
                "fit",
                "corner",
                "section",
                "section_position",
                "from_snap",
                "to_snap",
                "convention",
            ]
            .contains(&key)
            {
                *v = Value::Null;
            }
        }
        Value::Array(a) => {
            for v in a {
                freeze(doc, key, v);
            }
        }
        Value::Object(o) => {
            for (k, v) in o {
                freeze(doc, k, v);
            }
        }
        _ => {}
    }
}
macro_rules! fields {
    ($f:ident; $($v:ident),* $(,)?) => {$( $f.field(stringify!($v),$v); )*};
}
macro_rules! indexes {
    ($f:ident; $($v:ident:$max:expr),* $(,)?) => {$( $f.index(stringify!($v),$v,$max); )*};
}
fn kind_fields(kind: &mut Kind, f: &mut Fields<'_>) {
    use crate::{dialogs_plastic::Pl, dialogs_sheet::Sm, dialogs_surface::Surf, sketch_modify_ui::Mod};
    match kind {
        Kind::Assembly(crate::dialogs_assembly::Asm::NewComponent { activate, .. }) => f.field("activate", activate),
        Kind::Assembly(crate::dialogs_assembly::Asm::JointOrigin { frame, between_faces, .. }) => {
            fields!(f;frame,between_faces);
        }
        Kind::Assembly(crate::dialogs_assembly::Asm::Interference { clearance, .. }) => f.length("clearance", clearance),
        Kind::Assembly(crate::dialogs_assembly::Asm::MotionLink { ratio, .. }) => f.field("ratio", ratio),
        Kind::Assembly(crate::dialogs_assembly::Asm::Coupling(o)) => {
            f.field("internal", &mut o.internal);
            f.field("reverse", &mut o.reverse);
            for (i, value) in o.sizes.iter_mut().enumerate() {
                f.length(&format!("coupling.size.{i}"), value);
            }
        }
        Kind::Assembly(crate::dialogs_assembly::Asm::Cam(o)) => {
            f.index("follower", &mut o.follower, 2);
            f.length("radius", &mut o.radius);
            f.field("flip", &mut o.flip);
        }
        Kind::Assembly(crate::dialogs_assembly::Asm::Trace(o)) => {
            f.field("by_study", &mut o.by_study);
            f.field("samples", &mut o.samples);
        }
        Kind::Motion(crate::dialogs_motion::Mo::MotionStudy { steps, looping, speed, .. }) => {
            f.field("steps", steps);
            f.field("looping", looping);
            f.index("speed", speed, 4);
        }
        Kind::Motion(crate::dialogs_motion::Mo::Explode { scale, .. }) => f.field("scale", scale),
        Kind::Package(o) => f.field("keep_history", &mut o.keep_history),
        Kind::TextMove(o) => o.remember(f),
        Kind::Assembly(crate::dialogs_assembly::Asm::Constrain(form)) => {
            f.choice("constrain.rule", &mut form.rule);
            f.field("constrain.center", &mut form.center);
            f.field("constrain.center_pair", &mut form.center_pair);
            f.field("constrain.flip", &mut form.flip);
            f.length("constrain.offset", &mut form.offset);
            f.angle("constrain.angle", &mut form.angle);
        }
        Kind::Assembly(crate::dialogs_assembly::Asm::Joint(form)) => {
            f.index("joint.kind", &mut form.kind, crate::dialogs_assembly::TYPES.len().saturating_sub(1));
            f.field("joint.flip", &mut form.flip);
            f.field("joint.between_faces", &mut form.between_faces);
            f.angle("joint.angle", &mut form.angle);
            for (i, value) in form.offset.iter_mut().enumerate() {
                f.length(&format!("joint.offset.{i}"), value);
            }
            form.fit_limits(f.doc);
            let kind = form.joint_kind();
            for (i, (on, lo, hi)) in form.limits.iter_mut().enumerate() {
                f.field(&format!("joint.limit.{i}.on"), on);
                for (end, value) in [("min", lo), ("max", hi)] {
                    let key = format!("joint.limit.{i}.{end}");
                    if kind.is_angle(i) {
                        f.angle(&key, value);
                    } else {
                        f.length(&key, value);
                    }
                }
            }
        }
        Kind::Dome { height, spherical, reverse } => {
            f.length("height", height);
            fields!(f;spherical,reverse);
        }
        Kind::Dogbone(o) => {
            f.length("diameter", &mut o.diameter);
            f.length("gap", &mut o.gap);
            f.angle("max_angle", &mut o.max_angle);
            f.index("style", &mut o.style, 2);
            f.index("side", &mut o.side, 1);
        }
        Kind::TabSlot(o) => {
            f.index("layout", &mut o.layout, 1);
            f.field("count", &mut o.count);
            f.field("seed", &mut o.seed);
            for (key, value) in [
                ("spacing", &mut o.spacing),
                ("tab_width", &mut o.tab_width),
                ("end_distance", &mut o.end_distance),
                ("clearance", &mut o.clearance),
                ("thickness_clearance", &mut o.thickness_clearance),
                ("protrusion", &mut o.protrusion),
                ("width_jitter", &mut o.width_jitter),
                ("tip_chamfer", &mut o.tip_chamfer),
            ] {
                f.length(key, value);
            }
        }
        Kind::CellGrid(o) => {
            f.index("mode", &mut o.mode, 1);
            f.index("shape", &mut o.shape, 6);
            f.index("dot_grid", &mut o.dot_grid, 1);
            f.index("direction", &mut o.direction, 2);
            f.index("clip", &mut o.clip, 2);
            f.index("keepout_clip", &mut o.keepout_clip, 3);
            f.field("sides", &mut o.sides);
            f.field("seed", &mut o.seed);
            f.field("irregularity", &mut o.irregularity);
            f.field("snap_inset", &mut o.snap_inset);
            f.field("stagger", &mut o.stagger);
            f.field("through_all", &mut o.through_all);
            f.field("flip", &mut o.flip);
            f.angle("angle", &mut o.angle);
            f.angle("cell_angle", &mut o.cell_angle);
            for (key, value) in [
                ("corner_radius", &mut o.corner_radius),
                ("size", &mut o.size),
                ("web", &mut o.web),
                ("depth", &mut o.depth),
                ("margin", &mut o.margin),
                ("pitch_x", &mut o.pitch_x),
                ("pitch_y", &mut o.pitch_y),
            ] {
                f.length(key, value);
            }
        }
        Kind::FramePlate(o) => {
            f.index("shape", &mut o.shape, 1);
            f.index("pattern", &mut o.pattern, 2);
            f.field("count", &mut o.count);
            f.angle("angle", &mut o.angle);
            f.angle("pattern_angle", &mut o.pattern_angle);
            for (key, value) in [
                ("width", &mut o.width),
                ("height", &mut o.height),
                ("diameter", &mut o.diameter),
                ("thickness", &mut o.thickness),
                ("offset", &mut o.offset),
                ("x_offset", &mut o.x_offset),
                ("y_offset", &mut o.y_offset),
                ("hole_diameter", &mut o.hole_diameter),
                ("pitch_x", &mut o.pitch_x),
                ("pitch_y", &mut o.pitch_y),
                ("pitch_diameter", &mut o.pitch_diameter),
            ] {
                f.length(key, value);
            }
        }
        Kind::Gusset(o) => {
            f.index("placement", &mut o.placement, 2);
            f.index("profile", &mut o.profile, 1);
            for (key, value) in [
                ("leg1", &mut o.leg1),
                ("leg2", &mut o.leg2),
                ("thickness", &mut o.thickness),
                ("relief", &mut o.relief),
                ("clip", &mut o.clip),
                ("offset", &mut o.offset),
            ] {
                f.length(key, value);
            }
        }
        Kind::Pulley(o) => {
            f.index("profile", &mut o.profile, 2);
            f.field("teeth", &mut o.teeth);
            f.field("flanges", &mut o.flanges);
            f.field("bore", &mut o.bore);
            f.length("belt_width", &mut o.belt_width);
            f.length("bore_diameter", &mut o.bore_diameter);
            f.length("bore_offset", &mut o.bore_offset);
        }
        Kind::ScanAlign(o) => {
            // Named construction planes belong to their document and must be picked again.
            let mut frame = match o.target_frame.as_str() {
                "world" => 0,
                "XZ" => 1,
                "YZ" => 2,
                _ => 0,
            };
            f.index("target_frame", &mut frame, 2);
            o.target_frame = ["world", "XZ", "YZ"].get(frame).copied().unwrap_or("world").into();
            f.field("flip_normal", &mut o.flip_normal);
            f.field("flip_direction", &mut o.flip_direction);
        }
        Kind::ScaleInk { factor, .. } => f.field("factor", factor),
        Kind::InsertDesign(o) => {
            f.field("keep", &mut o.keep);
            f.field("flexible", &mut o.flexible);
        }
        Kind::InsertAirfoil(o) => {
            f.field("chord", &mut o.chord);
            f.field("pivot", &mut o.pivot);
            f.field("x", &mut o.x);
            f.field("y", &mut o.y);
            f.field("angle", &mut o.angle);
            f.field("flip", &mut o.flip);
        }
        Kind::InsertDrawing(o) => {
            f.field("x", &mut o.x);
            f.field("y", &mut o.y);
            f.field("scale", &mut o.scale);
            f.field("angle", &mut o.angle);
            f.field("dpi", &mut o.dpi);
            f.field("simplify", &mut o.simplify);
            f.field("auto", &mut o.auto);
            let mut origin = o.align == crate::dialogs_insert_drawing::Align::Origin;
            f.field("align_origin", &mut origin);
            o.align = if origin { crate::dialogs_insert_drawing::Align::Origin } else { crate::dialogs_insert_drawing::Align::Middle };
        }
        Kind::Part(o) => {
            f.field("flip", &mut o.flip);
            f.field("modeled", &mut o.modeled);
        }
        Kind::PartSize(o) => f.field("modeled", &mut o.modeled),
        Kind::RotateMember(o) => f.angle("angle", &mut o.angle),
        Kind::FrameTrim(o) => {
            f.index("end", &mut o.end, 2);
            f.length("gap", &mut o.gap);
            f.field("keep", &mut o.keep);
        }
        Kind::ShaftSpline(o) => o.remember(f),
        Kind::Weld(o) => weld(&mut o.panel, f),
        Kind::Shell { thickness, .. } => {
            fields!(f;thickness);
        }
        Kind::Draft { angle, .. } => {
            fields!(f;angle);
        }
        Kind::OffsetPlane { offset, .. } => {
            fields!(f;offset);
        }
        Kind::AnglePlane { angle, direction_only, through_axis } => {
            fields!(f;angle,direction_only,through_axis);
        }
        Kind::TangentPlane { angle, .. } => {
            fields!(f;angle);
        }
        Kind::Scale { factor, per_axis, factor_y, factor_z, .. } => {
            fields!(f;factor,per_axis,factor_y,factor_z);
        }
        Kind::OffsetFaces { distance, .. } => {
            fields!(f;distance);
        }
        Kind::Stock { margin, .. } => {
            fields!(f;margin);
        }
        Kind::Pipe { diameter, wall, hollow, operation } => {
            fields!(f;diameter,wall);
            indexes!(f;operation:3,hollow:1);
        }
        Kind::Emboss { depth, deboss, offset_x, offset_y, angle, .. } => {
            fields!(f;depth,deboss,offset_x,offset_y,angle);
        }
        Kind::Extrude {
            distance,
            auto_op,
            distance2,
            taper,
            taper_present,
            to_offset,
            start,
            all,
            thin,
            wall,
            wall2,
            direction,
            operation,
            wall_side,
            taper2,
            offset_start,
            symmetric_offset,
            all2,
            to_offset2,
            ..
        } => {
            fields!(f;distance,auto_op,distance2,taper,taper_present,to_offset,start,all,thin,wall,wall2,taper2,offset_start,symmetric_offset,all2,to_offset2);
            indexes!(f;direction:4,operation:3,wall_side:3);
        }
        Kind::Revolve { angle, operation, .. } => {
            fields!(f;angle);
            indexes!(f;operation:3);
        }
        Kind::Fillet { radius, chamfer, chain, distance2, angle, flip, setback, ctype, .. } => {
            fields!(f;radius,chamfer,chain,distance2,angle,flip,setback);
            indexes!(f;ctype:2);
        }
        Kind::PatternRect { count, spacing, count2, spacing2, extent, extent2, list, list2 } => {
            fields!(f;count,spacing,count2,spacing2,extent,extent2);
            f.lengths("list", list);
            f.lengths("list2", list2);
        }
        Kind::PatternCirc { count, angle, .. } => {
            fields!(f;count,angle);
        }
        Kind::Loft { operation, rail_fit, rail_type, tip } => {
            indexes!(f;operation:3,rail_fit:1,rail_type:1,tip:1);
        }
        Kind::MeshReduce { mode, count, percentage } => {
            indexes!(f;mode:1);
            fields!(f;count,percentage);
        }
        Kind::MeshSectionStack { from, to, spacing, extrude } => {
            fields!(f;from,to,spacing,extrude);
        }
        Kind::Split { sheet } => {
            indexes!(f;sheet:3);
        }
        Kind::DeleteFaces { heal } => {
            fields!(f;heal);
        }
        Kind::TransformFace { translate, axis, custom_axis, angle, explicit_pivot, origin } => {
            fields!(f;translate,custom_axis,angle,explicit_pivot,origin);
            indexes!(f;axis:3);
        }
        Kind::FingerJoint { count, clearance, inverted, edge_offset } => {
            fields!(f;count,clearance,inverted,edge_offset);
        }
        Kind::Measure { dual_units, spacing, .. } => {
            fields!(f;dual_units,spacing);
        }
        Kind::MeshEdit { command, delta, amount, plane, side, .. } => {
            fields!(f;delta);
            if *command == "mesh.align_plane_to_csys" {
                f.angle("amount", amount);
            } else {
                f.field("amount", amount);
            }
            indexes!(f;plane:2,side:1);
        }
        Kind::MeshConvert { tolerance, .. } => {
            fields!(f;tolerance);
        }
        Kind::Construct { t, .. } => {
            fields!(f;t);
        }
        Kind::PathPlane { t, .. } => {
            fields!(f;t);
        }
        Kind::Rib { web, thickness, depth, flip, normal, extend } => {
            fields!(f;web,thickness,depth,flip,normal,extend);
        }
        Kind::BoundaryFill { operation, .. } => {
            indexes!(f;operation:3);
        }
        Kind::Align { flip, components, axes, angle, .. } => {
            fields!(f;flip,components,axes,angle);
        }
        Kind::PathPattern { count, spacing, start, fraction } => {
            fields!(f;count,spacing,start,fraction);
        }
        Kind::Section { offset, flip, hatch, add, .. } => {
            fields!(f;offset,flip,hatch,add);
        }
        Kind::Move { x, y, z, rx, ry, rz, angle, mode, .. } => {
            fields!(f;x,y,z,rx,ry,rz,angle);
            indexes!(f;mode:4);
        }
        Kind::Combine { keep_tools, operation, offset, round_edges, picked_faces, radius, placement } => {
            fields!(f;keep_tools,offset,round_edges,picked_faces,radius);
            f.field("placement.on", &mut placement.on);
            f.field("placement.flip", &mut placement.flip);
            indexes!(f;operation:3);
        }
        Kind::ViewDxf { dashed, tolerance, zero_origin } => {
            fields!(f;dashed,tolerance,zero_origin);
        }
        Kind::SketchIntersect { bodies, projection_link, construction } => {
            fields!(f;bodies,projection_link,construction);
        }
        Kind::SketchProject { bodies, projection_link, construction } => {
            fields!(f;bodies,projection_link,construction);
        }
        Kind::Sweep { operation, opts } => {
            f.index("operation", operation, 3);
            sweep(opts, f);
        }
        Kind::Thread { designation, length, options, suggested, .. } => {
            if f.source.is_none() && suggested.as_deref() == Some(designation.as_str()) {
                designation.clear();
            }
            fields!(f;designation,length);
            let o = options;
            f.field("series", &mut o.series);
            f.field("class", &mut o.class);
            f.field("offset", &mut o.offset);
            f.field("to_bottom", &mut o.to_bottom);
            f.field("hand", &mut o.hand);
            f.field("starts", &mut o.starts);
            f.index("extent", &mut o.extent, 2);
            f.field("tip", &mut o.tip);
            f.field("chamfer_angle", &mut o.chamfer_angle);
            f.field("chamfer_depth", &mut o.chamfer_depth);
            f.field("steep_flank", &mut o.steep_flank);
            ease(&mut o.ease_out, f);
        }
        Kind::Hole { diameter, depth, kind, cb_diameter, cb_depth, cs_diameter, cs_angle, opts } => {
            fields!(f;diameter,depth,cb_diameter,cb_depth,cs_diameter,cs_angle);
            f.index("kind", kind, 2);
            let o = opts;
            f.field("hole.clearance", &mut o.clearance);
            f.choice("hole.clearance_size", &mut o.clearance_size);
            f.index("hole.clearance_fit", &mut o.clearance_fit, crate::dialogs_hole::CLEARANCE_FITS.len().saturating_sub(1));
            f.index("hole.head", &mut o.head, crate::dialogs_hole::SCREW_HEADS.len().saturating_sub(1));
            f.index("hole.far", &mut o.far, crate::dialogs::FAR_SEAT_LABELS.len().saturating_sub(1));
            if let Some(value) = &mut o.clearance_diameter {
                f.length("hole.clearance_diameter", value);
            } else if let Some(source) = f.source.and_then(|v| v.get("hole.clearance_diameter")).and_then(Value::as_str).filter(|v| v.len() <= 4096) {
                o.clearance_diameter = Some(source.into());
            }
            f.length("hole.far_diameter", &mut o.far_diameter);
            f.length("hole.far_depth", &mut o.far_depth);
            f.angle("hole.far_angle", &mut o.far_angle);
            f.field("hole.multiple", &mut o.multiple);
            f.field("hole.all", &mut o.all);
            f.field("hole.angled", &mut o.angled);
            f.field("hole.tip_angle", &mut o.tip_angle);
            f.field("hole.tapped", &mut o.tapped);
            f.field("hole.thread", &mut o.thread);
            f.choice("hole.thread_class", &mut o.thread_class);
            f.field("hole.thread_full_depth", &mut o.thread_full_depth);
            f.field("hole.thread_depth", &mut o.thread_depth);
            f.field("hole.hand", &mut o.hand);
            f.field("hole.modeled", &mut o.modeled);
            f.field("hole.drill", &mut o.drill);
            f.field("hole.bridge", &mut o.bridge);
            ease(&mut o.ease_out, f);
        }
        Kind::Primitive { fields, operation, .. } => {
            f.index("operation", operation, 3);
            for (key, value) in fields {
                f.field(key, value);
            }
        }
        Kind::EndCap(o) => {
            f.field("thickness", &mut o.thickness);
            f.field("use_offset", &mut o.use_offset);
            f.field("ratio", &mut o.ratio);
            f.field("offset", &mut o.offset);
            f.field("chamfer", &mut o.chamfer);
            f.index("direction", &mut o.direction, 1);
            f.index("inset_kind", &mut o.inset_kind, 1);
        }
        Kind::Frame(o) => {
            f.field("all", &mut o.all);
            f.field("continuous", &mut o.continuous);
            f.index("up", &mut o.up, 5);
            f.index("corner", &mut o.corner, 3);
            f.field("flip", &mut o.flip);
            f.field("fit_ends", &mut o.fit_ends);
            f.field("coped", &mut o.coped);
            f.length("gap", &mut o.gap);
            for (i, value) in o.offset.iter_mut().enumerate() {
                f.length(&format!("frame.offset.{i}"), value);
            }
            f.index("kind", &mut o.kind, solidcraft_engine::doc::frame::profile_kinds().len().saturating_sub(1));
            f.field("dims", &mut o.dims);
            f.index("anchor", &mut o.anchor, 10);
            f.field("angle", &mut o.angle);
            f.field("mirror", &mut o.mirror);
        }
        Kind::Surface(surface) => match surface {
            Surf::Offset { distance, chain, .. } => {
                fields!(f;distance,chain);
            }
            Surf::Stitch { tolerance, .. } => {
                fields!(f;tolerance);
            }
            Surf::Thicken { thickness, symmetric, operation, .. } => {
                fields!(f;thickness,symmetric);
                indexes!(f;operation:3);
            }
            Surf::Extend { distance, to_object } => {
                fields!(f;distance,to_object);
            }
            Surf::Morph { map_mode, scale, tolerance, flip_u, flip_v, swap_uv, keep_original } => {
                indexes!(f;map_mode:1);
                fields!(f;scale,tolerance,flip_u,flip_v,swap_uv,keep_original);
            }
            Surf::Fair { strength, iterations, keep_edges, tolerance, .. } => {
                fields!(f;strength,iterations,keep_edges,tolerance);
            }
            Surf::Match { order, cross_scale, reverse_target } => {
                fields!(f;cross_scale,reverse_target);
                indexes!(f;order:3);
            }
            Surf::Revolve { angle, symmetric, .. } => {
                fields!(f;angle,symmetric);
            }
            Surf::Loft { rail_fit, .. } => {
                indexes!(f;rail_fit:1);
            }
            Surf::Blend { continuity, bulge, stitch, .. } => {
                fields!(f;continuity,bulge,stitch);
            }
            Surf::Boundary { continuity, join, .. } => {
                fields!(f;continuity,join);
            }
            Surf::Patch { continuity, .. } => {
                fields!(f;continuity);
            }
            Surf::Ruled { distance, angle, flip, round, vector, mode, .. } => {
                fields!(f;distance,angle,flip,round,vector);
                indexes!(f;mode:2);
            }
            Surf::Trim { extend, stitch, face_normal, .. } => {
                fields!(f;extend,stitch,face_normal);
            }
            Surf::Untrim { outer, in_place, holes, .. } => {
                fields!(f;outer,in_place);
                indexes!(f;holes:2);
            }
            Surf::Extrude { distance, direction, edge, to_object, to_next, to_offset, taper, taper_present } => {
                fields!(f;distance,to_object,to_next,to_offset,taper,taper_present);
                f.index("direction", direction, 2);
                f.index("edge.method", &mut edge.method, 2);
                f.field("edge.vector", &mut edge.vector);
                f.field("edge.flip", &mut edge.flip);
            }
            Surf::Sweep(o) => sweep(o, f),
            _ => {}
        },
        Kind::Sheet(sheet) => match sheet {
            Sm::Perforate { diameter, pitch, margin, pattern, cut } => {
                fields!(f;diameter,pitch,margin,cut);
                indexes!(f;pattern:1);
            }
            Sm::Hem { length, gap, flip, .. } => {
                fields!(f;length,gap,flip);
            }
            Sm::Fold { angle, radius, flip, position, stays } => {
                fields!(f;angle,radius,flip);
                indexes!(f;position:3,stays:2);
            }
            Sm::Path { radius, .. } => {
                fields!(f;radius);
            }
            Sm::CornerJoin { flipped, kind, overlap, gap, .. } => {
                fields!(f;flipped);
                f.index("kind", kind, 2);
                f.length("overlap", overlap);
                f.length("gap", gap);
            }
            Sm::Convert { side, .. } => f.index("side", side, 1),
            Sm::Hardware { kind, thread, length } => {
                f.index("kind", kind, 3);
                f.choice("thread", thread);
                f.length("length", length);
            }
            Sm::FlatPattern { hardware_notes, .. } => f.field("hardware_notes", hardware_notes),
            Sm::Unfold { refold, .. } => {
                fields!(f;refold);
            }
            Sm::Flange {
                height,
                angle,
                radius,
                flip,
                distance,
                reverse,
                relief_size,
                then,
                position,
                height_from,
                relief,
                offset,
                ends,
                orientation,
                symmetric,
                bend_relief,
                ..
            } => {
                fields!(f;height,angle,radius,flip,distance,reverse,relief_size,then);
                indexes!(f;position:4,height_from:2,relief:4,orientation:2,bend_relief:3);
                f.field("symmetric", symmetric);
                f.length("offset", offset);
                for (i, value) in ends.iter_mut().enumerate() {
                    f.length(&format!("flange.end.{i}"), value);
                }
            }
            _ => {}
        },
        Kind::Plastic(plastic) => match plastic {
            Pl::Boss { diameter, height, hole_diameter, hole_depth, draft, fillet, ribs, rib_thickness, rib_length, rib_offset, .. } => {
                fields!(f;diameter,height,hole_diameter,hole_depth,draft,fillet,ribs,rib_thickness,rib_length,rib_offset);
            }
            Pl::Lip { groove, width, height, gap, outside, .. } => {
                fields!(f;groove,width,height,gap,outside);
            }
            Pl::Rest { round, width, length, height, draft, thickness, .. } => {
                fields!(f;round,width,length,height,draft,thickness);
            }
            Pl::SnapFit { hook, length, thickness, width, catch_depth, catch_length, base_height, new_body } => {
                fields!(f;length,thickness,width,catch_depth,catch_length,base_height,new_body);
                f.index("hook", hook, 3);
            }
            _ => {}
        },
        Kind::SketchModify(modify) => match modify {
            Mod::Scale { factor, .. } => {
                fields!(f;factor);
            }
            Mod::Offset { distance, distance2, instances, chain, flip, mode, .. } => {
                fields!(f;distance,distance2,instances,chain,flip);
                indexes!(f;mode:2);
            }
            Mod::Move { x, y, z, angle, copy, three_d } => {
                fields!(f;x,y,z,angle,copy,three_d);
            }
            Mod::Transform { x, y, factor, angle, .. } => {
                fields!(f;x,y,factor,angle);
            }
            Mod::PatternRect {
                count,
                spacing,
                count2,
                spacing2,
                alignment,
                alignment2,
                reversed,
                reversed2,
                distance,
                distance2,
                extent,
                extent2,
                list,
                list2,
                copy_at_end,
                copy_at_end2,
            } => {
                fields!(f;count,spacing,count2,spacing2,alignment,alignment2,reversed,reversed2,distance,distance2,extent,extent2,copy_at_end,copy_at_end2);
                f.lengths("list", list);
                f.lengths("list2", list2);
            }
            Mod::PatternCirc { count, angle, alignment, reversed, .. } => {
                fields!(f;count,angle,alignment,reversed);
            }
            Mod::Fillet3d { radius, .. } => {
                fields!(f;radius);
            }
            Mod::Corner { chamfer, size, distance2, angle, flip, ctype, .. } => {
                fields!(f;chamfer,size,distance2,angle,flip);
                indexes!(f;ctype:2);
            }
            Mod::Equation { start, end, tolerance, range_unit, form, .. } => {
                fields!(f;start,end,tolerance,range_unit);
                indexes!(f;form:1);
            }
            Mod::Divide { count, .. } => {
                fields!(f;count);
            }
            _ => {}
        },
        _ => {}
    }
}
fn weld(o: &mut crate::weld_panel::WeldPanelState, f: &mut Fields<'_>) {
    use crate::weld_panel::{Face, TYPES};
    let mut kind = TYPES.iter().position(|t| t.weld_type == o.weld_type).unwrap_or(0);
    f.index("weld.type", &mut kind, TYPES.len().saturating_sub(1));
    if let Some(info) = TYPES.get(kind) {
        o.weld_type = info.weld_type;
    }
    let mut face = match o.face {
        Face::Flat => 0,
        Face::Convex => 1,
        Face::Concave => 2,
    };
    f.index("weld.face", &mut face, 2);
    o.face = match face {
        0 => Face::Flat,
        2 => Face::Concave,
        _ => Face::Convex,
    };
    f.index("weld.groove", &mut o.groove, solidcraft_engine::doc::weld::GROOVES.len().saturating_sub(1));
    f.index("weld.root", &mut o.root, 2);
    f.index("weld.side", &mut o.side, 1);
    f.index("weld.ends", &mut o.ends, 2);
    f.index("weld.spot_look", &mut o.spot_look, 5);
    f.index("weld.tack_mode", &mut o.tack_mode, 2);
    // These symbolic values are choices/text, never references to source parameters.
    f.choice("weld.process", &mut o.process);
    f.word("weld.symbol_standard", &mut o.symbol_standard, solidcraft_engine::doc::weld::SYMBOL_STANDARDS);
    for (key, value) in [
        ("partial_penetration", &mut o.partial_penetration),
        ("add_fillet", &mut o.add_fillet),
        ("size_by_leg", &mut o.size_by_leg),
        ("blend_toes", &mut o.blend_toes),
        ("tangent_chain", &mut o.tangent_chain),
        ("spans", &mut o.spans),
        ("both_sides", &mut o.both_sides),
        ("staggered", &mut o.staggered),
        ("sharp_mitre", &mut o.sharp_mitre),
        ("merge_crossing", &mut o.merge_crossing),
        ("different_halves", &mut o.different_halves),
        ("field_weld", &mut o.field_weld),
        ("all_around", &mut o.all_around),
    ] {
        f.field(key, value);
    }
    f.field("span_count", &mut o.span_count);
    f.field("density", &mut o.density);
    f.length("overlap", &mut o.overlap);
    f.field("weld.n", &mut o.size.n);
    for (key, value) in [
        ("root_gap", &mut o.root_gap),
        ("span_pitch", &mut o.span_pitch),
        ("span_length", &mut o.span_length),
        ("weld.a", &mut o.size.a),
        ("weld.z", &mut o.size.z),
        ("weld.z1", &mut o.size.z1),
        ("weld.z2", &mut o.size.z2),
        ("weld.h", &mut o.size.h),
        ("weld.s", &mut o.size.s),
        ("weld.d", &mut o.size.d),
        ("weld.l", &mut o.size.l),
        ("weld.e", &mut o.size.e),
        ("weld.t", &mut o.size.t),
        ("weld.w", &mut o.size.w),
    ] {
        f.length(key, value);
    }
}
fn sweep(o: &mut crate::dialogs_sweep::SweepOpts, f: &mut Fields<'_>) {
    f.index("orientation", &mut o.orientation, 2);
    f.field("twist", &mut o.twist);
    f.field("scale", &mut o.scale);
    f.index("rail_fit", &mut o.rail_fit, 1);
}
fn ease(o: &mut crate::dialogs_thread::Ease, f: &mut Fields<'_>) {
    f.field("ease.fade", &mut o.fade);
    f.field("ease.length", &mut o.length);
    f.field("ease.short", &mut o.short);
}
pub(super) fn capture(app: &SolveApp, dialog: &Dialog) -> Value {
    let mut kind = dialog.kind.clone();
    // The reference must be picked again, but its retained offset must remain visible.
    if super::object_on(&dialog.inputs, super::FROM_OBJECT)
        && let Kind::Extrude { start, offset_start, .. } = &mut kind
        && !start.trim().is_empty()
    {
        *offset_start = true;
    }
    for value in crate::length_input::fields(&app.session.doc, &mut kind) {
        if !value.trim().is_empty()
            && let Ok(mm) = crate::length_input::eval(&app.session.doc, value, Unit::Length)
        {
            *value = format!("{mm} mm");
        }
    }
    // Additional lengths owned by compound forms are not all in length_input's UI conversion list.
    let length = |s: &mut String| {
        if !s.trim().is_empty()
            && let Ok(mm) = crate::length_input::eval(&app.session.doc, s, Unit::Length)
        {
            *s = format!("{mm} mm");
        }
    };
    match &mut kind {
        Kind::MeshEdit { command, delta, amount, .. } => {
            for v in delta {
                length(v);
            }
            if matches!(*command, "mesh.global_remesh" | "mesh.compare_scans" | "mesh.trim_plane" | "mesh.section") {
                length(amount);
            }
        }
        Kind::EndCap(o) => {
            length(&mut o.thickness);
            length(&mut o.offset);
            length(&mut o.chamfer);
        }
        Kind::Frame(o) => {
            for v in o.dims.iter_mut().flatten() {
                length(v);
            }
        }
        Kind::Thread { options, .. } => {
            length(&mut options.chamfer_depth);
            length(&mut options.ease_out.length);
        }
        Kind::Hole { opts, .. } => {
            length(&mut opts.thread_depth);
            length(&mut opts.ease_out.length);
            if let Some(s) = &mut opts.drill {
                length(s);
            }
        }
        Kind::Sheet(crate::dialogs_sheet::Sm::Flange { then, .. }) => {
            for (_, height, _) in then {
                length(height);
            }
        }
        Kind::Sheet(crate::dialogs_sheet::Sm::Path { radius }) => length(radius),
        Kind::Sheet(crate::dialogs_sheet::Sm::Perforate { diameter, pitch, margin, .. }) => {
            length(diameter);
            length(pitch);
            length(margin);
        }
        _ => {}
    }
    let mut fields = Fields { source: None, values: Map::new(), doc: &app.session.doc };
    kind_fields(&mut kind, &mut fields);
    let mut extra = Map::new();
    for key in super::remembered_extra_keys(&kind) {
        if let Some(v) = dialog.extra.get(*key) {
            let mut v = v.clone();
            freeze(&app.session.doc, key, &mut v);
            if bounded(&v, 0) {
                extra.insert((*key).into(), v);
            }
        }
    }
    let (through, mode) = dialog.facet_lasso.options();
    let scan = dialog.scan_copy.memory(&app.session.doc);
    let scan_fit = dialog.scan_surface_fit.memory(&app.session.doc);
    json!({"version":1,"confirmation":dialog.last_confirmation,"operation_manual":dialog.op_auto.manual,"to_object":dialog.inputs.iter().any(|i|i.label=="To Object"),"fields":fields.values,"extra":extra,"lasso":{"through":through,"mode":mode},"scan":scan,"scan_fit":scan_fit})
}
pub(super) fn restore(app: &SolveApp, dialog: &mut Dialog, saved: &Value) {
    if saved.get("version").and_then(Value::as_u64) != Some(1) {
        return;
    }
    if let Some(word) = saved["confirmation"].as_str().filter(|word| matches!(*word, "ok" | "apply" | "cancel")) {
        dialog.last_confirmation = word.into();
    }
    dialog.op_auto.manual = saved.get("operation_manual").and_then(Value::as_bool).unwrap_or(false);
    let old_joint_sides = match &dialog.kind {
        Kind::Assembly(crate::dialogs_assembly::Asm::Joint(form)) => Some(form.between_faces),
        _ => None,
    };
    if let Some(source) = saved.get("fields").filter(|v| bounded(v, 0)) {
        let mut fields = Fields { source: Some(source), values: Map::new(), doc: &app.session.doc };
        kind_fields(&mut dialog.kind, &mut fields);
    }
    match &dialog.kind {
        Kind::Assembly(crate::dialogs_assembly::Asm::JointOrigin { between_faces, .. }) => {
            crate::dialogs_assembly::sync_joint_origin_inputs(app, *between_faces, &mut dialog.inputs, &mut dialog.active);
        }
        Kind::Assembly(crate::dialogs_assembly::Asm::Constrain(form)) => {
            crate::dialogs_constrain::sync_inputs(app, form, &mut dialog.inputs, &mut dialog.active);
        }
        Kind::Assembly(crate::dialogs_assembly::Asm::Joint(form)) if !form.as_built => {
            if let Some(was) = old_joint_sides.filter(|was| *was != form.between_faces) {
                crate::dialogs_assembly::sync_joint_side_inputs(app, was, form, &mut dialog.inputs, &mut dialog.active);
            }
        }
        _ => {}
    }
    for key in super::remembered_extra_keys(&dialog.kind) {
        if let Some(value) = saved.get("extra").and_then(|e| e.get(*key)).filter(|v| bounded(v, 0)) {
            dialog.extra.insert((*key).into(), value.clone());
        }
    }
    if let Some(through) = saved["lasso"]["through"].as_bool() {
        let mode = saved["lasso"]["mode"].as_u64().filter(|m| *m <= 2).unwrap_or(0) as usize;
        dialog.facet_lasso.restore_options(through, mode);
    }
    dialog.scan_copy.restore_memory(&saved["scan"]);
    dialog.scan_surface_fit.restore_memory(&saved["scan_fit"]);
    if saved.get("to_object").and_then(Value::as_bool) == Some(true) {
        super::preset_to_object(dialog, true);
    }
}
