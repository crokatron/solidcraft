# Parasolid procedural surface migration audit

Source audit: 2026-12-03. This note records an existing route and required tests; it does not qualify a new Parasolid capability or report a completed export/reimport test.

## Existing geometry route

The migration added explicit unsupported arms for the upstream `Surface::Blend` and `Surface::Sweep` labels in `crates/io/src/parasolid_out/geometry.rs`. These arms are defensive; they are not the route a valid portable procedural face should take.

1. `emit_body_instance` in `crates/io/src/parasolid_out.rs` calls `record.validate()` before emitting geometry.
2. `solidcore/crates/solidcore-record/src/brep.rs` requires a Blend or Sweep face to carry `face.nurbs`, and requires that value to be Spline or RationalSpline. The face's domain and pcurves use that net's parameter space. `Face::parameters()` expresses the same selection.
3. The current XT writer already passes `face.nurbs.as_ref().unwrap_or(&face.surface)` to its geometry emitter. It selects the same carrier for fin UV mapping and trim endpoint evaluation. Therefore a valid procedural label reaches the existing spline/NURBS writer without a new fit or conversion.
4. Directly passing a procedural label without its required carrier remains unsupported. Bypassing validation or constructing a guessed net would not preserve the body.

## Exactness distinction

The portable record's `brep/blend.rs` distinguishes ExactRound from Procedural, Offset and BlendOffset definitions. For an ExactRound, its stored net is the exact surface. A general procedural blend uses a net certified within the definition's distance bound. `brep/sweep.rs` similarly describes a screw-sweep definition and its bounded net.

Writing the existing net preserves that NURBS carrier and its trim parameterization. It does not preserve a general procedural construction definition in XT, nor does a certified approximation become an exact procedural conversion because it is serialized without further approximation. A later qualification must report the existing bound and distinguish it from writer-added error. An arbitrary screw sweep need not have a finite exact NURBS representation.

Ordinary sweeps may already be recorded as spline faces; the new Sweep variant specifically covers a screw-motion definition. Do not infer coverage from a single straight sweep.

## Required regression gates

Use small public-safe CLI fixtures once the optimized executable is ready:

- A box with a constant-radius exact-class fillet.
- A variable-radius/procedural blend, recording its definition class and certified net bound.
- A regular profile/path sweep recorded as spline faces.
- A screw-swept wall such as a thread or coil, recording its bound.

For each, inspect surface labels and required NURBS carriers before export; save/reopen the design; export XT; independently parse and reimport it. Compare units, body names/count, material-shell closure, bounding boxes, volume and sampled boundary deviations within stated tolerances. Verify supported assembly placement separately. Test that missing/invalid carriers fail explicitly with no output presented as successful. Independent parsing and self-reimport are useful gates but do not prove NX interoperability; opening representative output in NX remains a separate qualification.

No production source changes were made for this audit.
