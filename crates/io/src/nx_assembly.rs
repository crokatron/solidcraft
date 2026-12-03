//! Resolve a native NX assembly opened from disk into one embedded import.
//! Read each sibling prototype once and retain each occurrence's own placement.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use solidcraft_cadmpeg::staged::{ExternalAssembly, ExternalAssemblyLengthUnit, ExternalOccurrence};
use solidcraft_doc::{IDENTITY, is_placement, mat_mul};
use solidcraft_kernel::{ImportRecords, RecordBody, StepImport, StepNode};

use crate::{IoError, RecordsRead, Result, StepFeature, StepNames, StepReader, limits, read_step_feature, records_import_feature, vfs};

type Matrix = [[f64; 4]; 4];

enum Prototype {
    Assembly(ExternalAssembly),
    Leaf(Arc<StepImport>),
}

enum Read {
    Assembly(ExternalAssembly),
    Leaf(Box<StepFeature>),
}

fn read(bytes: &[u8], path: &str, names: StepNames, reader: StepReader, saved_body: bool) -> Result<Read> {
    match read_step_feature(bytes, path, names, reader, None, saved_body) {
        Ok(feature) => Ok(Read::Leaf(Box::new(feature))),
        Err(error) if error.to_string().contains("nx/assembly.components-external:") => {
            let assembly = solidcraft_cadmpeg::staged::nx_external_assembly(path, bytes, limits::Kind::Step.limit()).map_err(IoError::Invalid)?;
            assembly.map(Read::Assembly).ok_or(error)
        }
        Err(error) => Err(error),
    }
}

/// Open an NX part and its external sibling prototypes. A user-specified scale applies only
/// to placement translations whose source parent does not declare its own units.
pub fn nx_import_from_path(
    bytes: &[u8],
    file: &str,
    names: StepNames,
    reader: StepReader,
    fallback_mm: Option<f64>,
    saved_body: bool,
) -> Result<StepFeature> {
    let assembly = match read(bytes, file, names, reader, saved_body)? {
        Read::Leaf(feature) => return Ok(*feature),
        Read::Assembly(assembly) => assembly,
    };
    assemble(assembly, bytes.len(), file, names, reader, fallback_mm, saved_body)
}

fn assemble(
    assembly: ExternalAssembly,
    size: usize,
    file: &str,
    names: StepNames,
    reader: StepReader,
    fallback_mm: Option<f64>,
    saved_body: bool,
) -> Result<StepFeature> {
    let root = vfs::canonicalize(file).map_err(|e| IoError::Invalid(format!("{file}: {e}")))?;
    let dir = Path::new(file).parent().unwrap_or(Path::new(".")).to_owned();
    let canonical_dir = root.parent().ok_or_else(|| IoError::Invalid(format!("{file}: missing assembly directory")))?.to_owned();
    let label = root.file_stem().and_then(|s| s.to_str()).unwrap_or("Assembly").to_owned();
    let mut walk = Walk {
        dir,
        canonical_dir,
        file,
        names,
        reader,
        fallback_mm,
        saved_body,
        bytes: size,
        visits: 0,
        parts: HashMap::new(),
        active: HashSet::new(),
        bodies: Vec::new(),
        originals: HashMap::new(),
        warnings: Vec::new(),
    };
    let first = Rc::new(Prototype::Assembly(assembly));
    walk.parts.insert(root.clone(), Rc::clone(&first));
    let tree = walk.node(&root, &first, &mut vec![label], IDENTITY, IDENTITY)?;
    let expected = walk.bodies.len();
    drop(walk.parts);
    let mut records = ImportRecords::new(walk.bodies, vec![tree], walk.warnings, "Siemens NX".to_owned());
    records.native = true;
    let feature = records_import_feature(
        RecordsRead { records, warnings: Vec::new(), freecad: false, preprocessor: String::new(), description: String::new() },
        file,
        names,
    )?;
    if feature.import.bodies.len() != expected || feature.import.bodies.iter().any(|b| b.refused.is_some()) {
        return Err(IoError::Invalid(format!("{file}: failed to restore the complete placed NX assembly")));
    }
    Ok(feature)
}

struct Walk<'a> {
    dir: PathBuf,
    canonical_dir: PathBuf,
    file: &'a str,
    names: StepNames,
    reader: StepReader,
    fallback_mm: Option<f64>,
    saved_body: bool,
    bytes: usize,
    visits: usize,
    parts: HashMap<PathBuf, Rc<Prototype>>,
    active: HashSet<PathBuf>,
    bodies: Vec<RecordBody>,
    originals: HashMap<(PathBuf, usize), usize>,
    warnings: Vec<String>,
}

impl Walk<'_> {
    fn child(&mut self, parent: &Path, name: &str) -> Result<(PathBuf, Rc<Prototype>)> {
        if name.is_empty()
            || name.contains(['/', '\\', ':'])
            || !crate::is_nx_part_path(name)
            || Path::new(name).file_name().and_then(|n| n.to_str()) != Some(name)
        {
            return Err(IoError::Invalid(format!("{}: invalid NX child filename {name:?}", parent.display())));
        }
        let candidate = self.dir.join(name);
        let file = candidate.to_string_lossy();
        vfs::check_design_path(&file, Some(self.file)).map_err(|e| IoError::Invalid(e.to_string()))?;
        let resolved = vfs::canonicalize(&file).map_err(|e| IoError::Invalid(format!("{} requires sibling {name}: {e}", parent.display())))?;
        if resolved.parent() != Some(self.canonical_dir.as_path()) || !crate::is_nx_part_path(&resolved.to_string_lossy()) {
            return Err(IoError::Invalid(format!("{}: {name} resolves outside its assembly directory or to a different format", parent.display())));
        }
        if let Some(part) = self.parts.get(&resolved) {
            return Ok((resolved.clone(), Rc::clone(part)));
        }
        let limit = usize::try_from(limits::Kind::Step.limit()).unwrap_or(usize::MAX);
        let bytes = vfs::read_design_path(&file, Some(self.file), limit.saturating_sub(self.bytes))
            .map_err(|e| IoError::Invalid(format!("{} requires {name}: {e}", parent.display())))?;
        self.bytes += bytes.len();
        let part = match read(&bytes, &file, self.names, self.reader, self.saved_body)
            .map_err(|e| IoError::Invalid(format!("{} requires {name}: {e}", parent.display())))?
        {
            Read::Leaf(feature) => {
                self.warnings.extend(feature.warnings.into_iter().map(|w| format!("{name}: {w}")));
                Prototype::Leaf(feature.import)
            }
            Read::Assembly(a) => Prototype::Assembly(a),
        };
        let part = Rc::new(part);
        self.parts.insert(resolved.clone(), Rc::clone(&part));
        Ok((resolved, part))
    }

    fn node(&mut self, file: &Path, part: &Prototype, path: &mut Vec<String>, local: Matrix, world: Matrix) -> Result<StepNode> {
        self.visits += 1;
        if path.len() > solidcraft_kernel::IMPORT_MAX_DEPTH || self.visits > solidcraft_kernel::IMPORT_MAX_VISITS {
            return Err(IoError::Invalid("NX assembly exceeds the import depth or occurrence limit".into()));
        }
        if !self.active.insert(file.to_owned()) {
            return Err(IoError::Invalid(format!("circular NX component reference to {}", file.display())));
        }
        let name = path.last().cloned().unwrap_or_default();
        let mut node = StepNode { name, transform: local, bodies: Vec::new(), items: Vec::new(), left_out: Vec::new(), children: Vec::new() };
        match part {
            Prototype::Assembly(a) => {
                if a.length_unit.is_none()
                    && a.occurrences.iter().any(|o| o.translation != [0.0; 3])
                    && let Some(scale) = self.fallback_mm
                {
                    let units = if scale == 25.4 { "inches" } else { "millimetres" };
                    let warning =
                        format!("{}: interpreted the unspecified component placement units as {units}, using the import option.", node.name);
                    if !self.warnings.contains(&warning) {
                        self.warnings.push(warning);
                    }
                }
                for occ in &a.occurrences {
                    let local = placement(occ, a.length_unit.as_ref(), self.fallback_mm, file)?;
                    let placed = mat_mul(&world, &local);
                    if !is_placement(&placed) {
                        return Err(IoError::Invalid(format!("{}: invalid accumulated placement for {}", file.display(), occ.file_name)));
                    }
                    let (child, part) = self.child(file, &occ.file_name)?;
                    path.push(if occ.name.trim().is_empty() { occ.file_name.clone() } else { occ.name.clone() });
                    node.children.push(self.node(&child, &part, path, local, placed)?);
                    path.pop();
                }
            }
            Prototype::Leaf(leaf) => {
                for (index, b) in leaf.bodies.iter().enumerate() {
                    let next = self.bodies.len();
                    if next >= solidcraft_kernel::IMPORT_MAX_BODIES {
                        return Err(IoError::Invalid("NX assembly exceeds the import body limit".into()));
                    }
                    if b.body.is_mesh() {
                        return Err(IoError::Invalid(format!("{}: child body {} lacks an exact B-rep", file.display(), b.name)));
                    }
                    let original = *self.originals.entry((file.to_owned(), index)).or_insert(next);
                    let first = original == next;
                    self.bodies.push(RecordBody {
                        name: b.name.clone(),
                        path: path.clone(),
                        instance: Some(node.name.clone()),
                        color: b.color,
                        paint: b.body.paint().cloned(),
                        hidden: b.hidden,
                        placement: Some(world),
                        brep: first.then(|| b.body.record().clone()),
                        face_origin: if first { b.face_origin.clone() } else { Vec::new() },
                        mesh: None,
                        copy_of: (!first).then_some(original),
                        sheet: !b.closed,
                    });
                    node.bodies.push(next);
                    node.items.push(original as u64 + 1);
                }
            }
        }
        self.active.remove(file);
        Ok(node)
    }
}

fn placement(occ: &ExternalOccurrence, unit: Option<&ExternalAssemblyLengthUnit>, fallback_mm: Option<f64>, file: &Path) -> Result<Matrix> {
    let scale = match unit {
        Some(ExternalAssemblyLengthUnit::Millimeter) => 1.0,
        Some(ExternalAssemblyLengthUnit::Inch) => 25.4,
        None if occ.translation == [0.0; 3] => 1.0,
        None => fallback_mm.ok_or_else(|| IoError::Invalid(format!(
            "{} does not declare units for the placement of {}. Choose millimetres or inches under NX assembly placement units in the import options.",
            file.display(), occ.file_name
        )))?,
    };
    let mut matrix = IDENTITY;
    for (row, values) in occ.rotation.iter().enumerate() {
        for (column, value) in values.iter().enumerate() {
            matrix[column][row] = *value;
        }
        matrix[3][row] = occ.translation[row] * scale;
    }
    if !is_placement(&matrix) {
        return Err(IoError::Invalid(format!("{}: invalid rigid placement of {}", file.display(), occ.file_name)));
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_external_parts_share_geometry_and_preserve_each_placement() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("parent.prt");
        std::fs::write(&root, [])?;
        let child = dir.path().join("cube.prt");
        std::fs::write(&child, include_bytes!("native_cad/fixtures/cube.prt"))?;
        let instance = |x| ExternalOccurrence {
            file_name: "cube.prt".into(),
            name: "cube".into(),
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [x, 0.0, 0.0],
        };
        let assembly = ExternalAssembly { occurrences: vec![instance(20.0), instance(60.0)], length_unit: None };
        let file = root.to_string_lossy();
        let import = || assemble(assembly.clone(), 0, &file, StepNames::default(), StepReader::SolidCraft, Some(1.0), false);
        let feature = import()?;
        let solidcraft_doc::FeatureKind::Import { records: Some(records), .. } = feature.kind else { return Err("expected embedded records".into()) };
        assert_eq!(records.bodies.len(), 2);
        assert!(records.bodies[0].brep.is_some());
        assert_eq!(records.bodies[1].copy_of, Some(0));
        assert!(records.bodies[1].brep.is_none());
        assert_eq!(records.tree[0].children[0].transform[3][0], 20.0);
        assert_eq!(records.tree[0].children[1].transform[3][0], 60.0);
        assert!(records.warnings.iter().any(|w| w.contains("millimetres")));
        std::fs::remove_file(child)?;
        assert!(matches!(import(), Err(e) if e.to_string().contains("requires sibling cube.prt")));
        Ok(())
    }

    #[test]
    fn native_rows_and_parent_units_become_column_major_mm() -> Result<()> {
        let file = Path::new("assembly.prt");
        let mut occ = ExternalOccurrence {
            name: "bracket".into(),
            file_name: "bracket.prt".into(),
            rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [0.0, 0.0, 2.0],
        };
        assert!(placement(&occ, None, None, file).is_err());
        let mm = placement(&occ, Some(&ExternalAssemblyLengthUnit::Millimeter), Some(25.4), file)?;
        assert_eq!(mm[3], [0.0, 0.0, 2.0, 1.0]);
        let inch = placement(&occ, None, Some(25.4), file)?;
        assert_eq!(inch[3], [0.0, 0.0, 50.8, 1.0]);
        assert_eq!(inch[0], [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(inch[1], [-1.0, 0.0, 0.0, 0.0]);
        occ.translation = [0.0; 3];
        assert!(placement(&occ, None, None, file).is_ok());
        occ.rotation[2][2] = -1.0;
        assert!(placement(&occ, None, None, file).is_err());
        Ok(())
    }
}
