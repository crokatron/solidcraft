# Custom feature migration and closed-loop verification

Started 2026-12-03. Target: upstream release `v0.54.1`. Source custom branch: `923475727c`, based on 0.40.1. Migration branch: `crokatron/update-0.54.1`. The original checkout and existing user documents are preserved.

## Completion gate

1. Resolve the upstream merge by feature intent, retaining newer upstream capabilities.
2. Build the desktop app and matching CLI with the pinned compiler. Run repository checks and appropriate regression tests; report failures explicitly.
3. Demonstrate each carried feature, including undo, save/reopen and invalid-input handling where relevant.
4. Complete each outstanding acceptance criterion in [FEATURE_REQUESTS.md](../FEATURE_REQUESTS.md). Related code or a visible button alone does not establish completion.
5. Have an independent review agent test the integrated result and record reproducible failures. Implementer fixes are retested by the reviewer until each item passes or has a concrete unresolved blocker. No blanket completion verdict while required items remain open.
6. Preserve user work before changing the running app, test in the foreground, and leave one app window open. Do not publish modified branded binaries without the applicable distribution permission.

## Implementation ownership

| Work | Owner | Initial status |
| --- | --- | --- |
| Document/history, engine, sketch, geometry, kernel | update_core | Merge resolution |
| UI, manipulators, shortcuts, input devices, viewport | update_ui | Merge resolution |
| Import/export, mesh appearance persistence, Parasolid | update_io | Merge resolution |
| Integration, dependencies, compiler, checks and backlog coordination | primary agent | In progress |
| Independent integrated review | Separate reviewer after integration | Pending |

## Feature preservation inventory

Final qualification against the definitive updated executable is **pending**. Provisional updated-build evidence is recorded below for selected workflows; it does not establish every behaviour in a row. Evidence from the original version remains a reproduction, not an updated-build pass.

| Area | Required behaviour |
| --- | --- |
| Move bodies/components | Handles-only frame edits, CSYS reference, axis alignment, reversal and floating distance/angle values |
| Geometry inference | Vertices, midpoints, cylindrical/conical centres and true virtual intersections; visible orange markers |
| Shortcut import | MTX mapping, unsupported/conflict report, persisted assignments |
| SpaceMouse | Per-device buttons, tap discovery, manual rows and disabled mappings |
| Mesh workspace | Dedicated ribbon and editable vertex/edge/face operations |
| Lasso cleanup | Through-selection default, reliable delete/isolate, undo and responsiveness |
| Repair/regions | Cleanup, island removal, holes, automatic region detection |
| Textured scans | Image/material/UV/colour import, persistence and supported-edit transfer |
| Remesh/decimation | Seam/feature preservation and retained appearance |
| Trim/alignment | Manipulated cutting plane; scan planes/datums, in-plane adjustment and symmetry |
| Reverse engineering | Guided workflow, scan copies/point clouds, sections and automatic profiles |
| Surface fitting | Bounded primitives/freeform, residuals, neighbour continuity and recipes |
| 3D sketching | Constraints/dimensions/freedom, axis guides, modifiers and line fillets |
| Surface extrusion | Edge/vector/normal extension and interactive extent handles |
| Feature interaction | OK/Apply/Cancel semantics, middle-click Apply and remembered options |
| Native readers | Supported independent NX/Parasolid imports, explicit incomplete-geometry failures |
| Exchange | Parasolid assembly/cavities and selected CAD-body STEP/XT export excluding scans |
| UI delivery | Import/Export ribbon, persistent notifications and copy-directory action |
| Local operation | Isolated preferences, local MCP, work-PC setup and recoverable documents |

## Outstanding requests

FR-001 through FR-023 retain their existing acceptance criteria. They are not marked complete by this migration plan. Persistent named regions and sampled exact CAD-to-scan measurements now have implementations, while complete acceptance remains subject to final tests. Additional robust primitive fitting, sequential datum constraints, associative reconstruction and moves, automatic patch networks, manufacturing documentation and native NX writing remain open. Android feasibility has been researched; its prototype and device qualification are pending (see [assessment](android-feasibility.md)). Native `.prt` writing must produce a genuine native file; relabelled STEP/XT is not acceptable.

## Review record

Evidence date: 2026-12-03. Source remains an uncommitted migration over `923475727c`, incorporating upstream tag `v0.54.1` (`c8cf30aafdb524964e11f46a48bc2ccd4009da0f`). Private designs, scans, recovery files and screenshots remain outside the repository.

### Current compilation and architecture gates

- The relocated kernel passed strict standalone `cargo clippy --manifest-path solidcore/Cargo.toml -p solidcore --lib -- -D warnings` in **1m26s**. The separate app test-compilation pass completed in **5m12s**; subsequent final-artifact builds remain necessary to qualify the complete frozen cohort.
- The resolved panic-site check passed against a capture whose **1,182 source-file SHA-256 hashes** were unchanged before/after collection. Independent review matched all 18 new precise proven rows to source guards and captured calls; all 1,287 pre-existing rows and all **254 open entries** remain unchanged. This establishes those safety obligations, not feature runtime acceptance.
- After relocation, the actual mesh scanner tests passed **11/11**, with **121 known decision sites and no new sites**. Thirty obsolete function exceptions were removed; the exact-CAD-reference guard remains covered. The broader repository run is still pending.
- The normal `app-geometry --base v0.54.1` gate also passed with **no new sites**. Eight newly obsolete ledger entries were removed; the 12 already stale upstream entries remain unchanged. A separate exact-pristine comparison corroborates the absence of added application geometry despite this checker's merge-base baseline.
- The optimized `goldens` kernel rerun passed **41/41 selected tests**: **30 scan/fitting/selection regressions**, **5 neighbouring-surface matching tests** and **6 manipulation/texture-transfer tests**, with no failures. This supersedes the earlier 29/30 scan result after its exact floating-point assertion was corrected to a derived error enclosure. The separate snap-name filter matched zero tests and provides no snap-test coverage. Earlier **20/20** bounded source-harness checks remain supplementary evidence; neither result qualifies every kernel test or the final app/CLI.
- An earlier native `cargo check -p solidcraft -p solidcraft-cli` passed in **4m06s**, before the later geometry relocation and safety corrections. The current source cohort still requires coherent compilation and runtime qualification.
- The current `layers --base v0.54.1` check passed for **52 crates**. The local kernel-coupling checker resolves an explicit baseline to the named commit itself (`exact_base`), so its log verifies comparison to **c8cf30aafd** during the uncommitted merge. There are seven direct dependencies and 3,119 references across seven app crates; engine references fell from 1,289 to 1,286. A run without the explicit baseline incorrectly compares inherited upstream changes to the older fork point. No coupling allowances were enlarged. The separate `app-geometry` checker still uses merge-base semantics and requires its separately recorded pristine-source comparison.
- The current **11/11 mesh scanner tests** and **121 known sites/no new sites** result above supersede the earlier pending-scanner note. Obsolete storage/display exceptions were removed rather than retained. Ordinary CAD geometry decisions remain subject to the exact-geometry gate.
- Custom remeshing now crosses the kernel adapter, and the independent NX/Parasolid byte-to-STEP converter crosses the CAD codec boundary. Configured input limits and strict incomplete-geometry refusals are retained.
- Earlier viewport and affected-crate test-compilation checks passed. These are compilation evidence; the full upstream CI suite, executed regressions and remaining failures must be recorded separately.

### Provisional updated-build runtime evidence

These observations used an updated native executable **before the final source freeze/build was qualified**. They establish useful reproduction evidence, not a final release verdict. Mandatory endpoint-routing and architecture fixes require a definitive optimized rebuild and retest.

| Workflow | Observed provisional result | Qualification limits |
| --- | --- | --- |
| PSU selected-body exchange | In the foreground, selected **Enclosure** while the reference scan remained visible. STEP and XT output each reopened as one closed CAD body with **two shells** and volume **21769.3545537503 mm³**. | Demonstrates this selected enclosure/cavity case; broader curved/procedural surfaces and commercial NX interoperability remain separate gates. |
| BMW textured remeshing | Foreground scan: **3,609,748 → 2,492,267** triangles with Global Remesh; decimation then produced **1,246,135** triangles. Undo/redo were exercised and the photographic appearance remained visible. | This is one authorized scan and one operation sequence, not all feature/seam or scan-size qualification. |
| Appearance persistence | Independent comparison of native copies confirmed matching original **JPEG bytes and material definitions**; UV cardinality matched the edited facet/corner counts. | Does not claim every UV value remains identical after topology changes, or that every texture chart is distortion-free. |
| Decimation response | Observed **4.73s**, including control/UI overhead. | A single observation, not a repeatable kernel-only benchmark or the subsecond cleanup target. |
| Legacy spatial constraints | **Ten** original-version compatibility fixtures reopened and solved through the provisional updated CLI. Independent review also exercised actual new-loader/native-solver/save/reopen migration. | Definitive executable rerun and wider sketch interaction testing remain pending. |

Additional provisional foreground cleanup checks used a private copy of the doorbell, leaving the original unchanged:

- Earlier click-return observations are superseded by three repeated closed-lasso checks: each deleted the same 21,221 of 900,255 facets, leaving 879,034, and undo restored all 900,255. Observed delete-to-inspected-result times were **1.415 / 1.169 / 1.217 s**, and undo times were **0.997 / 0.903 / 0.907 s**. The delete measurements include 0.24 s helper dwell and inspection overhead, while compilation ran concurrently. These are bounded foreground observations, not instrumented presentation latency or a general benchmark. The repeated-edit **subsecond target has not been met**.
- Lasso Isolate retained exactly its 21,221 selected facets, closed on OK and produced a continuous visible patch. Undo restored 900,255 facets.
- A named region containing those 21,221 facets was hidden/shown through the manager, excluded from a new lasso while hidden and recalled into Isolate. Native save/reopen retained the same valid region and the full source mesh. Final-artifact qualification remains pending.

Additional bounded foreground interaction checks on the executable identified by prefix **BBDADE** passed:

- Idle preselection, Ctrl-removal and Delete of the remaining empty selection left the two-wire spatial fixture intact. After reselecting its endpoints, Tangent added the native relation and reduced reported freedom from **9 to 4 DOF**. This exercises the repaired retention of spatial endpoint picks between clicks; it does not establish every constraint combination.
- Both **body** and **component** move workflows aligned a handle axis to a face and applied a **7 mm** move. Apply kept the tool open, Cancel preserved the already-applied placement, and Undo restored the previous placement. Captured inspection evidence is recorded in the private qualification artifacts `body-move-final.json` and `component-move-final.json`. These checks cover the demonstrated rigid placements, not associative moves or Move Parents.

These successful checks do not make BBDADE or the overall migration a qualified release. The final rebuild and complete test/review gates remain pending after the latest fixes.

The latest BMW foreground sequence on **BBDADE** also passed independent read-only checks of the private baseline, remeshed and decimated native saves:

- Triangle counts were **3,609,748 → 2,492,267 → 1,246,135**. Apply kept each tool open; Undo and Redo restored the expected model states. Observed time to the changed model was **6.231 s for Global Remesh** and **7.545 s for Decimate**, including control overhead. These newer observations supersede the earlier single 4.73 s decimation observation for this sequence; they are not kernel-only or general performance benchmarks.
- The independent harness confirmed finite geometry, valid UV cardinality and material rows in all three saves. Both exact material definitions and the **3,501,806-byte JPEG** were unchanged. Vertex colors were absent in every state, so this case qualifies texture/material preservation rather than vertex-color preservation. Original source hashes remained unchanged.
- Topology inspection reported zero invalid facets, nonmanifold edges or winding errors. Boundary-edge counts changed from **20,072 to 20,113**; preservation of an open scan's exact boundary is not claimed. These checks do not prove that every triangle is free of texture distortion or establish a geometric deviation bound.

These results cover this scan and operation sequence on BBDADE, which predates the latest command-registry rebuild. Complete final-artifact qualification remains pending.

### Implemented work still awaiting complete acceptance

- Persistent scan-region commands and manager support naming, reuse and explicit stale topology checks. Review identified hidden-face occlusion and source-packing bypasses; fixes exclude hidden facets from lasso occlusion and mask CPU/pick/GPU display geometry without changing source facet IDs. Final moved-body/render/picking/save/reopen acceptance is pending.
- Exact CAD deviation/probe commands and an asynchronous inspection manager expose tolerance, max/RMS, coverage and nearest-point witnesses. Colored measured dots are a **sampled overlay**, not a continuous dense surface deviation map.
- Automatic sections report maximum/RMS fitting error and conservatively recognize complete circular contours, with corner-preserving line fallback. Mixed automatic arc/spline reconstruction remains open.
- Saved legacy spatial relations migrate onto the upstream solver. Endpoint colon aliases, generic endpoint tangency and selection-specific snapping ownership received mandatory compatibility fixes. Their definitive runtime regressions must pass before delivery.
- Android research is documented without an Android build/device/MCP claim. Native `.prt` writing remains blocked by the absence of a demonstrated independent native NX writer. STEP assembly exchange remains explicitly STEP.

### Definitive CLI native-reader preflight

After an optimized rebuild completed in **11m08s**, a private harness snapshotted the matching CLI and bundle before running six authorized local NX `.prt` cases. This prevents the running checks from locking build outputs. That earlier CLI SHA-256 was `97662a358b3a269ddb33c66164c03498f407e816b137be85c1a9beb70092c766`. The complete six-case sequence was subsequently repeated as **`registry-final`** against the newly paired Preview 0.54.1 CLI, SHA-256 **`be96e7505d0d8e8a58c65bbbf45e6441ab9bf21fa86b294c5b586c0fb2c21b82`**, and bundle SHA-256 `5a14e8d036e5d06498ade1f2faa252adaf0267a0908a8ef013f01f42cb932efa`. The newer executable reproduced every result below, including save/reopen measurements and the five explicit refusals, with all six original source hashes unchanged. This qualifies the stated native-reader cases on the newer paired CLI; it does not imply that the complete release gates have passed. Detailed fixture paths, source hashes, scripts and native copies remain outside Git.

- **One analytic spacer imported successfully through `doc.open`**, the built-in native dispatcher. It reopened from a private native save with one closed body, one shell, eight faces, fourteen edges and eight vertices. Its analytic faces were two planes, two cylinders and four cones; bounds were 17 × 17 × 16 mm, volume 3161.22760767473 mm³ and area 1511.190612712665 mm². Name, closure, topology, face families and bounds matched on reopening; volume/area agreed within 1e-8.
- **Three external-component assemblies were explicitly refused**, including the previously reported frame assembly. The reader reported `nx/assembly.components-external`: child geometry resides outside the source part. Loading children at identity placements is not an acceptable workaround; prototype binding, units, parent/CSYS transforms and complete dependency resolution remain required.
- **Two additional part files were explicitly refused** with `nx/feature.suppression-unresolved` and `no-selected-body-writer`. The strict reader did not substitute an incomplete evaluated state.
- The six-file preflight was repeated on candidate CLI **`c90896ed49ae7f16675adc8bab8b60f0e873d7a59c3153822a7e8ac05df43959`**, with snapshotted matching bundle SHA-256 `e555cd7afb2a20e8240a64dbc7178cb50f677a28d2afd0d747ff2488bf47712f`. TV SPACER again imported, saved and reopened with matching measurements; the other five files retained the explicit refusals described above. All six originals remained unchanged. This remains bounded reader evidence for that candidate, not a complete application verdict.
- Every original source hash remained unchanged. No NX installation or commercial translator was used. Successful import still reported source-schema/history limitations, including an unverified source kernel dialect and native construction records omitted from STEP. Closure alone does not establish full source-feature reconstruction or general NX fidelity.

This is **one successful supported-case import and five honest unsupported-case refusals**, not six successful imports or completion of FR-016. `file.import` is the plugin-import route; its absence of an enabled `.prt` plugin must not be confused with the native `doc.open` reader's result.

### Bounded surface and alignment carryover checks

The outside-repository Rust harness was repeated against the optimized candidate associated with CLI SHA-256 **`c90896ed49ae7f16675adc8bab8b60f0e873d7a59c3153822a7e8ac05df43959`**. It linked release engine `f0c87dc073518c31` (library SHA-256 `98b31e1fa42f50aba3883e634171a4739e7197d6456fea06c1908a75d88b480d`) and its fingerprint-matched kernel (SHA-256 `9886a6adb943919494dfb91ac8c1a303668fe93e6cb20991e3fb95a8b8fb0532`). It invoked production Session/kernel APIs with public synthetic inputs, without reproducing fitting or matching implementations. **Eight tests passed**, reproducing the measurements below. This qualifies those bounded cases for that candidate; subsequent scoped-capture, IO and viewport-handle corrections still require a matching final rebuild and retest.

| Bounded fit | Measured maximum / RMS error (mm) | Retained topology and exchange |
| --- | --- | --- |
| Plane | 0 / 0 | One open face with an outer loop and a real hole; STEP reopen retained both loops. |
| Cylinder, nominal radius 10 mm | 0.011108 / 0.008730 | Fitted radius agreed within 0.0001 mm; one face/two loops survived STEP. |
| Cone, nominal half-angle atan(0.4) | 0.011482 / 0.007819 | Half-angle agreed within 0.01°; one face/two loops survived STEP. |
| Bicubic freeform | 0.001179 / 0.000739 | A 4 × 4 control net with a real hole; one face/two loops survived STEP. |

Each fit measured **395** source vertices/facet centres. These are sampled support-surface residuals, not continuous mesh deviation certificates. Open-sheet and zero-volume diagnostics were expected and asserted, rather than treating sheets as closed solids.

- Native-engine neighbouring-patch tests exercised **G1 and G2 separately**, preserving the fixed neighbour and parametric results through Undo/Redo and native reopen. Both showed sampled seam gap 1.47e-13 mm and normal angle 7.87e-13°. G2's sampled curvature jump was 6.31e-15/mm; G1 retained a nonzero curvature jump, as expected. The matcher also reported a regularity verification and a seam bound for these supported affine boundary parameterizations. Each pair stitched to one open shell with two faces and reopened from STEP with both faces.
- The existing bounded-plane refit, stale-mask/refit rejection and paired-landmark mirror-plane workflow tests passed against the same libraries. A further sequential test aligned to **XY, XZ and YZ with both normal signs**, then applied 90° clocking and in-plane offsets 8.5/-12.25 mm. All six combinations retained plane coincidence (reported distance 0 mm, angular error below 1.1e-14°) and passed Undo/Redo/native reopen.
- All four fit families explicitly rejected disconnected support. Nonfinite flow and out-of-range facets were refused; no substitute surface was accepted.

This is bounded primitive/single-patch and supported-neighbour evidence. It does **not** establish automotive Class A quality, arbitrary trim matching, a general patch network, automatic whole-scan symmetry or persistent multi-datum alignment constraints. Private harness source, build/run scripts, dependency hashes and output remain outside Git; no production source changed for these checks.

### Remaining final qualification

Optimized desktop/CLI pairs have been built, including the C908 candidate identified above. The **41/41 selected optimized kernel tests**, mesh-scanner checks and bounded candidate runtime results are passed evidence for their stated scope. Subsequent scoped-capture, IO and viewport-arrow overlap corrections require another matching build and regression cycle; the full workspace checks and complete final-artifact qualification are **still pending**. Earlier foreground observations do not automatically qualify a later executable. Record the qualified source revision, executable identities, executed tests and independent retests before marking the migration deliverable. Keep the protected user session/recovery intact and finish with one updated application window open.

No blanket completion is asserted for FR-001 through FR-023. Automatic patch networks, associative reconstruction/move/parents, broader fitting, manufacturing documentation and other incomplete acceptance criteria remain tracked in the backlog. Distribution and branded-build permission are separate from local runtime qualification.
