//! Compatibility commands and mobility reporting backed by the native 3D constraint solver.
use crate::model::Result;
use crate::{Axis, Sketch, SketchError, WireConstraintKind, WirePoint};
use serde::{Deserialize, Serialize};
use solidcraft_geom::prelude::*;
#[path = "wire_freedom.rs"]
mod freedom;
pub use freedom::{SpatialFreedom, SpatialPointFreedom};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    Coincident,
    Tangent,
    Distance,
    DeltaX,
    DeltaY,
    DeltaZ,
    Radius,
    Angle,
    Fix,
}
fn invalid(s: &str) -> SketchError {
    SketchError::Invalid(s.into())
}
impl Sketch {
    pub fn wire_operand(&self, name: &str) -> Option<Vec<WirePoint>> {
        if let Some(w) = self.wire_index(name).and_then(|i| self.wires.get(i)).filter(|w| w.link.is_none()) {
            let a = WirePoint { wire: w.id.clone(), index: 0 };
            let b = WirePoint { wire: w.id.clone(), index: w.fit.len().checked_sub(1)? };
            return Some(if a == b { vec![a] } else { vec![a, b] });
        }
        let (wire, end) = name.rsplit_once('.').or_else(|| name.rsplit_once(':'))?;
        let w = self.wire_index(wire).and_then(|i| self.wires.get(i)).filter(|w| w.link.is_none())?;
        let index = match end {
            "start" => 0,
            "end" => w.fit.len().checked_sub(1)?,
            _ => end.parse().ok()?,
        };
        (index < w.fit.len()).then(|| vec![WirePoint { wire: wire.into(), index }])
    }
    pub fn solve_wire_constraints(&mut self, hold: Option<(&str, usize)>) -> Result<()> {
        let hold = hold.map(|(wire, index)| WirePoint { wire: wire.into(), index });
        let r = self.solve_wires(hold.as_ref());
        if r.ok { Ok(()) } else { Err(invalid(&r.failure(|id| format!("spatial constraints conflict: {id}")))) }
    }
    pub fn add_spatial_relation(&mut self, relation: Relation, a: &str, b: &str) -> Result<String> {
        let aa = self.wire_operand(a).ok_or_else(|| invalid("select an editable 3D endpoint"))?;
        let bb = self.wire_operand(b).ok_or_else(|| invalid("select another editable 3D endpoint"))?;
        let pair = aa
            .iter()
            .flat_map(|a| bb.iter().map(move |b| (a, b)))
            .filter(|(a, b)| a.wire != b.wire)
            .filter_map(|(a, b)| Some((self.wire_point_at(a)?.dist(self.wire_point_at(b)?), a.clone(), b.clone())))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .ok_or_else(|| invalid("pick two different spatial curves"))?;
        let (_, a, b) = pair;
        let mut trial = self.clone();
        let kind = match relation {
            Relation::Coincident => WireConstraintKind::Coincident { a: a.clone(), b: b.clone() },
            Relation::Tangent => {
                let operand = |p: &WirePoint| -> Result<(Vec<WirePoint>, bool, usize, solidcraft_kernel::api::record::Vec3)> {
                    let w = self.wire_index(&p.wire).and_then(|i| self.wires.get(i)).ok_or_else(|| invalid("missing tangent curve"))?;
                    let end = w.fit.len().checked_sub(1).ok_or_else(|| invalid("empty tangent curve"))?;
                    if p.index != 0 && p.index != end || end == 0 || w.link.is_some() {
                        return Err(invalid("pick ends of two editable open curves"));
                    }
                    if w.arc.is_some() {
                        let [aa, mm, bb] = w.fit.as_slice() else { return Err(invalid("invalid arc fit points")) };
                        let arc = crate::arc_from_3_points(*aa, *mm, *bb).ok_or_else(|| invalid("degenerate tangent arc"))?;
                        let t = arc.normal.cross(w.fit[p.index] - arc.center).normalized().ok_or_else(|| invalid("degenerate tangent"))?;
                        Ok((
                            (0..3).map(|index| WirePoint { wire: p.wire.clone(), index }).collect(),
                            true,
                            p.index,
                            if p.index == 0 { t } else { -t },
                        ))
                    } else {
                        if solidcraft_geom::catmull_rom::is_closed(&w.fit) {
                            return Err(invalid("closed curves have no tangent ends"));
                        }
                        let near = if p.index == 0 { 1 } else { end - 1 };
                        let t = (w.fit[near] - w.fit[p.index]).normalized().ok_or_else(|| invalid("zero tangent"))?;
                        Ok((vec![p.clone(), WirePoint { wire: p.wire.clone(), index: near }], false, 0, t))
                    }
                };
                let (aa, a_arc, a_end, ta) = operand(&a)?;
                let (bb, b_arc, b_end, tb) = operand(&b)?;
                WireConstraintKind::CurveTangent { a: aa, b: bb, a_arc, b_arc, a_end, b_end, same_direction: ta.dot(tb) > 0. }
            }
            _ => return Err(invalid("use the dimension command for a dimensional relation")),
        };
        let id = trial.add_wire_constraint(kind)?;
        trial.solve_wire_constraints(None)?;
        *self = trial;
        Ok(id)
    }
    pub fn add_spatial_dimension(&mut self, relation: Relation, a: &str, b: Option<&str>, value: f64) -> Result<String> {
        if !value.is_finite() {
            return Err(invalid("spatial dimension must be finite"));
        }
        let aa = self.wire_operand(a).ok_or_else(|| invalid("select an editable 3D curve or point"))?;
        let first = aa.first().cloned().ok_or_else(|| invalid("missing first spatial point"))?;
        let second = if let Some(b) = b {
            self.wire_operand(b).and_then(|v| v.first().cloned()).ok_or_else(|| invalid("missing second spatial point"))?
        } else {
            aa.last().cloned().ok_or_else(|| invalid("missing second spatial point"))?
        };
        let kind = match relation {
            Relation::Distance => WireConstraintKind::Distance { a: first, b: second, value },
            Relation::DeltaX | Relation::DeltaY | Relation::DeltaZ => WireConstraintKind::AxisDistance {
                a: first,
                b: second,
                axis: match relation {
                    Relation::DeltaX => Axis::X,
                    Relation::DeltaY => Axis::Y,
                    _ => Axis::Z,
                },
                reversed: value < 0.,
                value: value.abs(),
            },
            Relation::Radius => WireConstraintKind::Radius { arc: first.wire, value },
            Relation::Angle => {
                let b = b.ok_or_else(|| invalid("angle needs two spatial lines"))?;
                let mut k = self.angle_kind(&first.wire, b).ok_or_else(|| invalid("angle needs two spatial lines"))?;
                k.set_value(value);
                k
            }
            _ => return Err(invalid("this relation is not a driving dimension")),
        };
        let mut trial = self.clone();
        let id = trial.add_wire_dimension(kind, None, false)?;
        trial.solve_wire_constraints(None)?;
        *self = trial;
        Ok(id)
    }
    pub fn set_wire_dimension(&mut self, id: &str, value: f64) -> Result<()> {
        if !value.is_finite() {
            return Err(invalid("spatial dimension must be finite"));
        }
        let mut trial = self.clone();
        let c = trial.wire_constraints.iter_mut().find(|c| c.id == id).ok_or_else(|| invalid("unknown spatial dimension"))?;
        if !c.kind.is_dimension() {
            return Err(invalid("the spatial relation has no driving value"));
        }
        c.kind.set_value(value);
        trial.validate_wire_constraints()?;
        trial.solve_wire_constraints(None)?;
        *self = trial;
        Ok(())
    }
    pub fn fixed_wire_points(&self, name: &str) -> Result<Vec<WirePoint>> {
        if let Some(w) = self.wire_index(name).and_then(|i| self.wires.get(i)) {
            return Ok((0..w.fit.len()).map(|index| WirePoint { wire: w.id.clone(), index }).collect());
        }
        self.wire_operand(name).ok_or_else(|| invalid("unknown spatial geometry"))
    }
    pub fn fix_wire_geometry(&mut self, name: &str) -> Result<Vec<String>> {
        let mut trial = self.clone();
        let mut ids = Vec::new();
        for p in self.fixed_wire_points(name)? {
            let at = trial.wire_point_at(&p).ok_or_else(|| invalid("missing spatial point"))?;
            ids.push(trial.add_wire_constraint(WireConstraintKind::Fix { p, at, exprs: None })?);
        }
        trial.solve_wire_constraints(None)?;
        *self = trial;
        Ok(ids)
    }
}
fn residual(sk: &Sketch, wires: &[crate::Wire], relations: &[&crate::WireConstraint]) -> Option<Vec<f64>> {
    let mut trial = sk.clone();
    trial.wires = wires.to_vec();
    trial.wire_constraints = relations.iter().map(|c| (*c).clone()).collect();
    trial.native_wire_residuals()
}
