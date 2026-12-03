# Independent migration review — 0.54.1

Review started 2026-12-03. Target: upstream `v0.54.1` prerelease plus the custom fork based on `923475727c`. **Full-request acceptance remains open.** Latest focused, coherent actual UI unit: **55/55 passed**, including all 12 cases previously failing in the broad run, remembered Extend target selection, per-feature safe settings, Text Apply/Undo, native 3D controls, selected CAD exports and notification retention. Actual foreground E46 Extend body-picking/Undo and independent production-library notification tests also passed. Evidence and exact artifact bounds are recorded at the end of this report.

The complete earlier broad run was **27,243 passed / 31 failed / 105 skipped / zero aborts**: 19 registered or pristine-proven baseline/platform cases, 11 corrected fixture assumptions, and one real remembered Extend defect subsequently fixed and retested. This is not a full green-suite claim. The unfinished feature backlog, subsecond delete target and exchange acceptance remain open. In particular, independent native NX export is unavailable, and the standalone Parasolid writer's latest minimal cube **failed actual NX acceptance**, despite passing internal roundtrips. No reader-only/internal pass should be read as a Siemens interoperability qualification. A later full-CI hostile-parameter run found a real GLB/JSON convenience-wrapper panic; its narrow object-validation fix has passed independent source review but requires a rebuilt engine and runtime retest. The 55-case result qualifies the earlier unchanged UI cohort, not this later engine patch.

Review and implementation are normally separated. Narrow implementation/test corrections explicitly assigned to this reviewer were independently reviewed by another owner and retested. Private scans, models, probes and runtime logs remain outside this repository.

## Findings and retest queue

| ID | Severity | Finding | Evidence / reproduction | State |
| --- | --- | --- | --- | --- |
| RV-001 | P1 | Old custom spatial constraints need an actual serialization bridge. | In `92347572`, a constraint is `{id, kind: "coincident", a: {wire,index}, b: {wire,index}}`. Updated `wire_solve::WireConstraint` derives `Deserialize` with flattened `WireConstraintKind`, which requires `type`. `Sketch.wire_constraints` uses that native type directly. At first inspection, `spatial-constraint-native-bridge.rs` contained a comment only and no migration step. Opening an old constrained sketch must be tested before saving any user document. Include every old relation, not just coincident. | Reported to primary and IO/spatial implementer. Core owner has staged an actual JSON migration plus regression tests. Closed for the tested compatibility defect: definitive-build format scheduling, native solve, SC container roundtrip and matching CLI replay passed. Ten old-version cases and new native endpoint workflows are covered; full 3D UI acceptance remains separate. |
| RV-002 | Incomplete acceptance | Saved-region hidden state is not yet a hide/select workflow. | `mesh.region.visibility` updates a saved flag; first source inspection found no UI renderer/picker or region-manager consumption of the saved regions. Test hiding one region while its complement stays visible/pickable, then undo/reopen. | Primary agent reports actual provisional foreground Hide/Show/Recall, hidden-area lasso exclusion and save/reopen passed. Reviewer independently passed core lifecycle/staleness. Final artifact and remaining coverage still pending. |
| RV-003 | Incomplete acceptance | Genuine native NX `.prt` export remains absent. | `file.export_nx_assembly` writes STEP and explicitly rejects `.prt`. The existing independent reader is not an encoder. Successful STEP/XT exchange or synthetic decoder fixtures do not prove native output. | FR-017 remains research/open; no native-write pass. |

RV-001 was a source-level compatibility defect. Its fix has passed the bounded legacy fixture checks recorded below; final artifact retesting remains required. RV-002 and RV-003 are acceptance gaps, not claims of newly introduced regressions.

## Required test matrix

The matrix defines required coverage. Bounded provisional passes are recorded below; unobserved portions remain pending. Old-version evidence and implementer reports do not automatically pass the updated build.

| Area | Fixture / actions | Required assertions |
| --- | --- | --- |
| Baseline | Build desktop and matching CLI; run required repository checks | Correct pinned compiler and target revision; no compile failures; record any gates not executed |
| Old custom documents | Copies of old SC documents, including textured mesh, fitted surface recipes and constrained spatial sketch | Open without silently dropping fields; expected bodies/features/appearance; save to a new file and reopen; originals untouched |
| Spatial relation migration | Synthetic old JSON for Coincident, Tangent, Fix, Distance, DeltaX/Y/Z, Radius and Angle | Preserved identities, operands, values/targets and intended geometry; native new save roundtrip; explicit failure for unsupported inputs |
| 3D sketch constraints | Line/arc/spline endpoint tangency and coincident relations in arbitrary orientation | Coincidence and tangent direction hold numerically; invalid/conflicting edit atomic; driving dimensions and reference units remain correct |
| Spatial freedom | Free, fixed, partly constrained and conflicting points | Honest remaining-freedom display; oversized/uncounted state explicit; Ctrl/Shift/axis guide cues match the tool |
| Body movement | Reposition handles onto face centre, edge midpoint, vertex and virtual intersection; align axes; enter offset | Handles-only leaves body geometry/volume unchanged; object mode follows frame; reversal and undo correct |
| Component movement | Repeat on nested/transformed component placements | Correct world/local transforms; no unintended sibling or parent movement; save/reopen retains placement |
| Notifications and command repetition | Export, copy-directory, dismiss; OK/Apply/Cancel and middle-click | Notification persists until dismissal; correct copied path; Apply repeats without closing; Cancel changes only pending state |
| Preferences | Synthetic legacy settings plus MTX import and SpaceMouse disabled/manual button rows | Existing unrelated settings preserved; supported/conflicting/unsupported assignments reported; restart roundtrip |
| Textured scan import | Small OBJ/MTL/image fixture with a UV seam, vertex colours and two materials | Correct orientation, colours and image; seam stays separate; save/reopen and OBJ export/reimport |
| Textured edit/remesh | Delete/isolate, undo, decimate and global remesh the fixture | Attributes stay associated with surviving/new geometry; protected seams preserved; explicit reduction limitations |
| GPU texture pipeline | Existing authored-scan pixel test and moving/aligned scan | WGSL validation and expected pixels; camera orbit does not reupload unchanged geometry; region colours/highlights remain usable |
| Scan lasso | Through-selection around a closed scan, repeated deletion and isolate | No unintended swiss-cheese holes; correct complement; undo restores facets/attributes; foreground timings include median/p95 and scan size |
| Plane trim/alignment | Manipulate cutting plane; align extracted plane to CSYS; in-plane rotation/translation and reversal | Preview matches result; aligned plane stays aligned; undo and save/reopen |
| Sections/profiles | Known lines/arcs/circles/corners and interrupted/noisy sections | Editable curve types; maximum/RMS error, curve-count/tolerance controls; meaningful corners and holes retained |
| Primitive/surface fitting | Analytic noisy partial plane/cylinder/cone/sphere fixtures; bounded trimmed freeform patch | Correct fitted dimensions/residuals, reasonable boundaries and holes, explicit unsupported cases |
| Patch continuity | Neighbouring supported patches with G1/G2 targets | Positional/tangent/curvature diagnostics and editable controls; no claimed general automotive network from a single patch |
| Saved scan regions | Save/rename/combine/recall/hide/remove; point move, topology edit, undo/reopen | Membership stable where predictable, no duplicates, stale topology explicit and safe, hidden regions also handled by picking |
| CAD-to-scan deviation | Analytic plane/sphere or closed solid with known offsets and holes | Correct sign/distance convention, interactive colours and legend, probes and coverage; no mesh-only result labelled exact CAD distance |
| CAD-only export picker | One CAD body plus visible reference mesh and hidden CAD cover | STEP/XT panel selects only requested CAD bodies; scan not written; hidden selected body stays selected; no files before confirmation |
| Parasolid cavities/assembly | One and two sealed cavities; nested component assembly; selected PSU enclosure copy | Independent reimport preserves closed solid, shells/regions, units, placements/names, volumes and bounds; assembly path distinct from flattened subset |
| Native imports | Supported analytic/synthetic PRT/XT/XB and known unsupported representation | No installed NX dependency; complete geometry or actionable refusal; no silently incomplete solid |
| Associativity | Change source region/datum/profile and move reference | Intended dependencies update; broken references explicit; one-step undo; Move Parents semantics tested separately |
| Manufacturing delivery | Drawing dimensions/sections/tolerances plus export/reimport | Deliverable remains usable and units/topology/placements/names verified; record format losses |
| Android feasibility | Documented build/input/rendering route and bounded prototype | Distinguish feasibility study from a runnable Android package; no desktop-parity claim without evidence |

## Observed execution record

- Source documents, changed schemas, export routes and region implementation inspected.
- Primary agent reports `cargo check -p solidcraft-viewport-gpu` and `--tests` compilation passed. These were not runtime GPU tests and are not independently repeated here.
- First whole-app compilation log ended in three kernel compile errors. The primary agent owns the fix/build loop. The reviewer has not started a competing Cargo process or opened a second application window.
- Independently executed the preserved old release CLI to generate nine valid synthetic legacy `.sc` documents: fixed point + driving distance; negative X/Y/Z distances; arc radius; 90 degree angle; coincidence; line/line tangent; line/arc tangent. Every fixture was saved successfully by the old executable. Fixtures and recipes are outside the repository in `%LOCALAPPDATA%/SolidCraftBuild/independent-review-0541`. These establish genuine old serialization; they do not yet establish new-build compatibility.
- A first angle recipe using a string failed old command validation; rerunning with its documented numeric degrees succeeded. The failed recipe was corrected before creating the angle fixture.


## Targeted execution queue (not yet run)

The following existing tests were located for the first runnable build. Passing them is necessary but does not substitute for foreground acceptance or independently checking exchange output.

- Doc: `actual_old_fork_document_keeps_driving_distance_and_fixed_point`, `every_legacy_relation_is_translated_without_losing_orientation`.
- Engine: `named_scan_regions_`, `textured_mesh_split_subdivide_and_delete_preserve_seams_and_undo`, spatial constraint/frame tests and old-fixture CLI replay.
- IO: `texture_uv_seams_materials_and_images_survive_import`, `authored_scan_appearance_blob_roundtrip_and_truncation`, `linked_scan_imports_keep_embedded_textures_in_json_and_containers`, `parasolid_` tests including one/two closed cavities. Own writer/reader roundtrip is internal consistency evidence; target-tool interoperability remains separate.
- GPU: `authored_scan_samples_image_uvs_and_vertex_colors` must actually execute, including its adapter availability outcome; compilation alone is insufficient.
- UI: CAD body picker tests, handles-only body/component tests, saved-region hidden render/pick checks and visible application workflow.


### Independently executed legacy conversion — PASS (bounded)

Compiled a standalone harness with Rust 1.98 and the preserved release `serde_json` dependency, importing the **actual updated** `spatial-constraint-native-bridge.rs` module by path. A minimal `DocError::Invalid`/`Result` wrapper supplies its containing-crate error type; the implementation is neither copied nor replaced. No Cargo process or application window was started.

All nine old-CLI-generated documents passed conversion. Assertions cover all nine relation kinds, original IDs, operands, values and fixed-point targets; negative axis distances retain sign through `reversed`; tangent orientation metadata remains unchanged; wire geometry remains byte-equivalent at JSON value level; running the migration twice is idempotent; converted JSON roundtrips; an unknown legacy relation is rejected. Harness: `%LOCALAPPDATA%/SolidCraftBuild/independent-review-0541/migration-actual-step.rs`.

**Limit:** this pass proves the conversion function only. New full-document migration scheduling, native constraint deserialization/solving, evaluation, drawing and application save/reopen are still pending. RV-001 is not closed until that path passes.


### Region visibility follow-up source review

The implementation now has an asynchronous validated region manager and derived display mesh. It degenerates hidden triangles while retaining facet ordering, preserving per-corner appearance lookup. This is implementation evidence, **not** a visual/picking pass. The primary agent is fixing the following review findings in a closed loop:

| ID | Finding at inspection | Required regression |
| --- | --- | --- |
| RV-004 | `build_shared_tris` took original body indexed triangles after checking only triangle count against the masked display mesh. Masking retains the count, so this fast path can restore hidden triangles beneath the textured layer. `Instances::place` also passed `true` to `add_placement` instead of the computed hidden-region LOD flag. | Inspect generated GPU indices for a two-facet mesh with one hidden facet; test ordinary/textured, hover and selected highlight. Hidden triangles cannot reappear through base shading, LOD or highlight. |
| RV-005 | Visible-only lasso originally computed occlusion against the complete scan before subtracting hidden facet ranges. | Two parallel overlapping layers: hide front; turn Through off; rear remains selectable. New exclusion-aware engine path is now being added; test actual UI use and depth result. |
| RV-006 | Several secondary pick/occlusion paths used raw mesh: bulk marquee, visible-profile occlusion and CSYS-origin occlusion. | Hidden scan cannot intercept marquee/hover, hide a visible sketch profile, or hide the origin. Test point/edge measurement and snap tools too. |
| RV-007 | Visibility replacement initially cleared masks for every revision before worker completion. Rigid placements also use different shared/local versus moved CPU meshes. | Unrelated commands must not flash hidden triangles or expose selectable hidden facets; test moved scan and transformed component, unrelated edit, undo, redo, save/reopen and document switch. Source/placement identity guard must reject stale results. |

Additional targeted coverage: overlapping hidden regions use union semantics; showing one preserves overlap hidden by another; stale topology unhides safely with an explicit stale reason; hide all facets produces no pickable phantom; material/UV seams and saved source geometry remain unchanged. Test normal, wireframe, glass, whole-body hover/selection and region-colour modes. Framing currently uses original geometry bounds; document whether Frame All frames the complete scan or only visible facets.


### Native NX writer options — primary-source check, 2026-12-03

No ready independent native writer was established by this check. The live [cadmpeg support matrix](https://raw.githubusercontent.com/cadmpeg/cadmpeg/main/docs/format-support.md) still declares NX SPLMSSTR and legacy-CFB writing unavailable. [CAD Exchanger's official table](https://cadexchanger.com/formats/) marks Siemens NX as read-only, while STEP and Parasolid are read/write. The official [HOOPS Exchange format matrix](https://docs.techsoft3d.com/hoops/exchange/start/supported-formats.html) lists NX among imports but omits it from exports.

These commercial product tables are useful negative evidence against assuming that any general CAD SDK supplies `.prt` writing; no commercial software, SDK, internals or code was accessed or installed. This is a bounded review of documented options, not proof that no vendor anywhere can provide such a writer. The independent clean-room writer remains research with the minimum-native-document and external acceptance blockers described in `docs/native-nx-export-research.md`.


Follow-up inspection observed the primary agent adding a source-mesh identity guard to `build_shared_tris` and forwarding the actual LOD flag from `Instances::place`. This addresses RV-004's source path; the GPU-buffer and visual tests remain pending. `mesh_textures::make` directly reads the supplied triangle indices and preserves matching corner-array slots, so its output should keep degenerate hidden facets degenerate; this remains a source inference until executed.

**RV-008 — repeated texture preparation risk:** replacement validation currently builds a fresh masked mesh for every document revision, even when source mesh and hidden-range union are unchanged. `MeshTextures` caches by mesh/appearance Arc identity, so unrelated edits can trigger full packing/upload of the textured scan again. Test immutable masked-mesh identity and texture generation across unrelated CAD edits, region rename, save and repeated camera movement. Reuse the previous derived mesh when its exact source and canonical hidden membership are unchanged; a cache must remain guarded against document switching and changed topology.


Latest source recheck: source identity guarding, LOD flag forwarding, raw ray/marquee masking hooks, document-UID async stamping, canonical hidden union and previous masked-Arc reuse are now present. The new `derived_scan_mask_never_uses_original_body_gpu_triangles` regression asserts packed GPU corner degeneracy while preserving facet slots/source geometry; the region cache regression checks rename identity and showing the region. These are appropriate targeted regressions, but neither test has executed in this review yet. RV-004 through RV-008 remain **fix implemented, retest pending**, rather than closed.


### Public unified Move route audit

Traced the public Move/Copy controller rather than the old browser-only component facade: `canvas` triad clicks/centre drag call the shared snap controller; `dialogs_move::handle_rows` feeds both body and occurrence selection into it; `viewport` calls its geometry picker; engine exact geometry supplies circular centres, cylinder/cone face-axis centres, midpoint and genuine 3D line intersections. Preview transforms are removed before geometry queries and applied back to markers. Occurrence previews resolve their placed body names through the unified controller. This establishes reachability in source only.

**RV-009:** handle snap ownership used `targets()` alone. In non-copy component mode that function intentionally returns empty body/component-copy lists, while occurrence targets live in `placements()`. Consequently different component selections shared the same owner key and could retain an armed pick/result/inferred target. Reported to UI owner: include actual occurrence paths and session identity, then switch selected components while a pick is armed and verify no stale draft is applied. Runtime fix/retest pending.

Required public-path tests: handles-only cylinder centre/origin plus face-normal axis alignment for body and component; virtual corner inferred after two edge hovers with no dropdown change; transformed nested components; confirm world/local placement correctness and sibling invariance; uncheck handles-only and align to named CSYS; undo/reopen; Cancel pending draft; Apply repeats. Old facade-only tests cannot pass these criteria.


RV-009 source recheck: unified snap owner now includes session UID and actual occurrence placements. UI implementer reports custom component tests rewritten onto public unified Move/Copy and old facade removed. This report has not yet been independently executed; it is not a pass. Focused runtime cases include automatic centre/virtual-corner inference, axis click alignment, scoped CSYS alignment, handles-only arrow/value editing, repeat Apply and selection-change state reset.


### Independently executed automatic-circle core tests — PASS

Rust 1.99.1 standalone `--test` harness imports actual updated `crates/geom/src/scan_profile.rs` by absolute module path, reexports the matching optimized-build geom prelude, and links matching optimized `solidcraft_geom`/`solidcore_record` plus transitive artifacts. No implementation was copied or replaced; no Cargo process or GUI started. Result: **3 passed, 0 failed, 0 ignored**.

- `recognizes_translated_circle_and_reports_polyline_chord_error`: centre/radius and maximum segment-interior deviation assertions.
- `noisy_circle_passes_but_one_outlier_cannot_be_hidden`: bounded noise accepted, single outlier not silently trimmed.
- `rejects_partial_arcs_polygons_ellipses_and_degenerate_lines`: conservative refusal cases.

Harness: `%LOCALAPPDATA%/SolidCraftBuild/independent-review-0541/scan-profile-actual.rs`. Initial linking waited for the real new solidcore artifacts; no stale dependency was substituted. This proves the three core math regressions only. Editable profile UI, reported fitting errors on imported sections, corner/hole preservation, undo and persistence remain pending, so FR-002 is not marked complete.


### Independently executed full document/native spatial migration — PASS (nine fixtures)

After the actual new doc/sketch libraries became available, compiled a second Rust 1.99.1 harness linked to the matching optimized-build libraries. It calls the real `solidcraft_doc::format::read` on each old-CLI-generated document JSON, so this tests migration scheduling and native `Sketch` deserialization as well as the conversion function. It then calls actual native `solve_wires`, requires success without timeout/uncounted freedom, checks every fit point stays within `1e-5` of the already-valid source geometry, serializes via actual `Document::to_json`, reopens and compares constraints and wire data exactly. **All nine documents passed.**

| Fixture | Native DOF after solving |
| --- | ---: |
| Fix + distance | 2 |
| Fix + negative X / Y / Z distance | 2 each |
| Radius | 8 |
| Angle | 11 |
| Coincident | 9 |
| Line/line tangent | 7 |
| Line/arc tangent | 10 |

Harness: `%LOCALAPPDATA%/SolidCraftBuild/independent-review-0541/migration-full-doc.rs`. This closes the core-format/native-solver compatibility failure for the tested legacy cases. Full `.sc` container loading, evaluated application/CLI geometry and visible interaction still require end-to-end testing. No Cargo or application window was started by the reviewer.


### Independently executed IO roundtrips — PASS (bounded)

All tests below link actual new optimized-build public libraries in outside-repository Rust harnesses. No Cargo process or GUI was started.

- **Old SC containers:** all nine original old-CLI `.sc` containers load through actual `solidcraft_io::read_design`, save through `write_design_container` and reopen with matching complete document JSON/native constraints. New copies live only beside the synthetic scratch fixtures (`migration-container.rs`).
- **Selected CAD export:** eight cases: STEP and Parasolid text for an offset box, cylinder, one enclosed cavity and two enclosed cavities. Each source model also contains a reference scan, but export explicitly selects only its CAD body. Reimport yields exactly one closed body, expected volume (6000; 250π; 11300; 10600 mm³) and shell counts (1; 1; 2; 3). `cad-export-roundtrip.rs` calls actual public export/import/kernel APIs. These are internal consistency checks, not independent NX interoperability or assembly qualification. UI selection remains separate.
- **Textured IO:** synthetic OBJ has two facets, a UV seam, vertex RGB, two material factors and a small PNG. Actual import/model evaluation/native container save-reopen preserves full appearance exactly. OBJ/MTL/image export-reimport preserves UVs, corner colours, material factors, MIME type and exact image bytes (`textured-io-roundtrip.rs`). Texture asset filenames intentionally change during export; the harness was corrected to compare semantic payloads instead of requiring the original filename. Remesh/decimate, GPU pixels and large BMW-scan performance remain untested here.


### Genuine RTX 3090 authored-texture pixels — PASS (provisional build)

Executed actual new public `Renderer`/`Frame` and WGSL through wgpu 30, using the existing pixel test's offscreen setup adapted to public APIs in an external harness. Hardware policy is mandatory; an unavailable adapter/readback is a test failure, never a skip. Both executions reported **NVIDIA GeForce RTX 3090**.

| UV | Vertex RGBA | Read-back RGBA | Result |
| --- | --- | --- | --- |
| (0.75, 0.5) | (255,255,255,255) | (0,255,0,255) | PASS |
| (0.25, 0.5) | (128,255,255,255) | (128,0,0,255) | PASS |

Harness: `%LOCALAPPDATA%/SolidCraftBuild/independent-review-0541/authored-texture-hardware.rs`. No visible window or desktop control was used. This establishes actual texture sampling and vertex-colour multiplication on the user's 3090; it does not establish the complete BMW edit/remesh workflow or orbit/delete performance.

**Final-artifact gate:** the primary agent reports further parser, formatting and boundary fixes in progress. All runtime passes above are bounded evidence for their tested artifacts. Retarget/rerun relevant harnesses after the final rebuild, then execute the matching CLI/foreground workflow before release acceptance.


### Matching CLI provisional end-to-end checks — PASS

Actual `target/optimized/release/solidcraft-cli.exe` reports 0.54.1. All fixtures are synthetic and outside the repository; the user's live application and private scans were untouched.

- **Legacy sketches:** all nine original old-version SC files loaded, ran `sketch.inspect`, saved to new SC and evaluated on reopen (18 successful CLI processes). Every sketch reports solved/`wires_ok`; saved constraint counts/IDs remain intact and wire JSON exactly matches source.
- **Textured remesh/decimate:** generated a 12×12 mm grid, 288 facets, vertex colours, two materials and PNG texture. Global remesh at 0.75 mm produces 576 facets; 50% decimation produces 144. Native save/reopen verification requires unchanged full materials/image bytes, complete corner arrays and correct UV-to-position mapping (maximum observed error <4×10⁻⁸); vertex colour interpolation differs from analytic gradient by at most one byte. Separate CLI edit/undo/save and edit/undo/redo/save runs restore exact original/edited positions, triangles and full appearance. This is a small synthetic functional pass, not BMW performance qualification.
- **Saved regions:** canonicalizes A/B intervals, combines union, renames, hides, recalls and persists through reopen. Point movement keeps membership valid. Deleting a facet marks regions stale and refuses recall with topology reason; undo restores valid recall; removing one named region preserves others. The initial wrong revision 0 was explicitly refused; the CLI-open revision is 1. No visual-hide/picking pass is implied.
- **Exact CAD deviation:** analytic 10 mm box probes return outside +2, inside −5, corner-distance √13, boundary 0 and unsigned inside 5 mm. Thirty-two scan samples 2 mm above the box report zero failed samples, RMS 2 mm, 0% within 1 mm and 100% within 3 mm.
- **Automatic sections:** 128-sided cylindrical scan and concentric tube generate one/two editable native circle curves. Reported maximum fit error 0.00150602 mm is below the requested 0.01 mm. Evaluated annulus retains a selectable hole. New SC roundtrip matches and undo removes the generated sketch.

Observed save warnings: sketch-only fixtures have no evaluated body cache; textured-grid saves report the cache could not fit or be encoded and will rebuild on open. Geometry/appearance container checks passed despite these warnings; large-scan reload/performance is still unqualified.

These results remain provisional until the matching final rebuild and targeted rerun required above. They do not close broad remaining manufacturing, automatic patch-network, associative Move, Android or native NX writer requests.


Texture-edit verification was strengthened and rerun successfully: both edited grids retain total area 144 mm², no triangle crosses the protected x=6 material boundary, and each facet retains the correct textured/untextured material on its geometric side. A tenth genuine old-version fixture (arbitrary-XYZ line/spline endpoint tangency) also passes matching CLI load/inspect/save with unchanged wires and no conflicts; it is included in the final rerun script.


Private foreground qualification follow-up: the reviewer independently loaded the primary agent's baseline/remesh/decimate copies read-only through actual IO and Model evaluation. Attribute cardinalities, finite UV/geometry values, valid indices and exact full embedded material/image identity passed provisionally. Input paths, scan data, harness and detailed results remain outside Git. This integrity check does not establish pixel-perfect UV reprojection or bounded geometric deviation; foreground appearance/timing evidence belongs to the primary agent's separate checks. A definitive-artifact rerun remains required.


## Definitive-build rerun preparation

After the final native check, inspected current source/documentation read-only. No additional critical implementation defect was established in this pass. Session UID clearing and kernel-thread-backed region workers are present. Known capability gaps remain; source presence does not close them.

The outside-repository final CLI runner now additionally creates new native sketches using colon endpoint IDs, fixes/joins endpoints, and applies line/spline or line/arc tangency. It will assert solved geometry and expected remaining freedom (4 and 1 respectively). This specifically tests the newly corrected live command route instead of relying only on old-document migration. The library runner recompiles against final artifacts and includes actual hardware texture pixels and read-only private-scan integrity checks. Both scripts passed syntax checks; runtime execution is waiting for the primary agent's definitive-build completion signal.


### Primary-agent foreground evidence — provisional, separately observed

The primary agent reports the following actual visible-app checks on a private scan copy. The reviewer did not independently operate the UI for these actions. Original private documents, copies, screenshots and detailed logs remain outside Git.

| Visible workflow | Reported result | Timing scope |
| --- | --- | --- |
| Closed lasso → Delete → Apply | 21,180 facets removed from 900,255, leaving 879,075; undo restores 900,255 | 0.925 s including 0.24 s synthetic control/hover dwell; undo command 0.744 s |
| Closed lasso → Isolate → OK | Exactly the 21,221 selected facets retained; screenshot shows continuous rectangular patch; reported invalid topology count 0; undo restores 900,255 | 0.248 s including control dwell |
| Named region Hide / Show / Recall | Saved 21,221-facet region; actual Hide removes the rectangular area; lasso over that hidden area selects no facets; Show and UI Recall restore a 21,221-facet isolate selection | No repeated-edit median/p95 measured |
| Named-region persistence | Saved/reopened private copy contains 900,255 facets and valid reusable 21,221-facet region | Functional persistence check |

These provide provisional foreground evidence toward FR-001 and FR-003, not a final release pass or an independent reviewer UI replay. Command/control timings are not claimed as instrumented presentation-to-screen latency; repeated-edit median/p95 is still unmeasured. Final-artifact replay remains required. Primary-agent logs/screenshots use the local `update-doorbell*` evidence group outside the repository.


### MCP cutover audit — source-reviewed, runtime pending

Read CLI/Remote/control/MCP source and tests only; did not read configuration secrets or token files, launch a server, change settings or operate the GUI.

Both aliases can use the same qualified absolute CLI with `mcp --connect 127.0.0.1:27878 --all-tools`, targeting one explicitly bound GUI. Explicit connect never silently falls back to a headless model. However, the proxy can start before the GUI: successful MCP initialization, `tools/list` or locally generated `find_commands` results alone do **not** prove GUI attachment. Initialization identifies the CLI, while the `version` tool routes to the application's read-only metadata and reports `mode: app`.

Required post-cutover smoke sequence for each alias:

1. MCP `initialize` using protocol `2025-06-18`, then `notifications/initialized` and `tools/list`; require `initialize.serverInfo.version` 0.54.1 and listed `version`, `describe_command` and `call_command` with all-tools enabled. This rejects a stale proxy process even if it can reach the new GUI.
2. `tools/call` → `version`, arguments `{}`: require application version 0.54.1 and `mode: app`. Record source commit and the qualified executable SHA256; an uncommitted merge can still embed its parent HEAD commit.
3. `tools/call` → `describe_command`, arguments `{"id":"mesh.region.list"}`, and then `{"id":"scan.compare_cad"}`. These query the remote GUI's engine and prove new command routes, unlike local discovery alone.
4. `tools/call` → `call_command`, arguments `{"id":"document.revision","params":{}}`, through both aliases; require the same active document identity/revision. A read-only `mesh.region.list` call can further verify the live route. Do not change tabs or create/delete geometry for this smoke test.

The shared newline-JSON control client remains compatible in source and refreshes launch authentication through normal token discovery. `SOLIDCRAFT_CONTROL_DIR`, when overridden, must agree between GUI and proxies; `SOLIDCRAFT_SETTINGS_DIR` is separate. Preserve explicit file-access policy and unrelated configuration fields; retain backups. Do not copy static launch tokens into configuration or expose their values. Avoid `--in`, `--headless` and `--render-gpu` for these live aliases (connected render-gpu is explicitly rejected). Two aliases share one application state and must not issue competing mutations.


Primary agent additionally reports a provisional foreground stale-region check: UI Recall → actual Isolate → OK changes topology; the manager shows an explicit stale-topology reason and disables Recall/Hide. Undo restores the same valid membership. An initial test click selected the manager's generic footer rather than the primary feature footer because both exposed the same generic control handle; the private test helper was scoped to the primary dialog card and the action was rerun correctly. This was an automation-target ambiguity, not evidence of an Isolate application failure. Final UI automation must scope duplicate generic handles to the intended window.


### RV-010 — Auto Sections UI hides fitting evidence (FR-002, fix/retest pending)

Primary-agent foreground use exposed missing visible fitting metrics. Independent source inspection confirms `mesh_report.rs`'s Auto Sections branch displays the summary plus name, offset and closed-profile count, then returns. It omits the backend's per-profile maximum/RMS error, sample count and curve families, so backend/CLI numerical passes alone do not satisfy the user-facing acceptance criterion. The summary label also needs wrapping for a usable report.

Primary agent assigned the UI correction and tests to the UI owner. Retest must inspect the actual report after generated profiles: show measured maximum/RMS with mm units, sample count and actual curve families, both overall and per profile where supported; retain readable wrapped text and scrollable rows. Confirm the displayed values come from the completed backend result and survive normal report reopening.

The reported provisional foreground example generated three editable open profiles (curve counts 3/49/1) at three stations with tolerance 0.05 mm; undo worked. Its 0.435 s control timing includes synthetic hover dwell and is not a repeated-edit benchmark. **Do not qualify the current binary as final:** the UI fix requires another definitive rebuild and foreground retest. Detailed screenshot evidence remains local only.


Immediate circle-fit math recheck after the minimal Clippy iterator correction: imported the exact updated source again and executed its three tests; **3 passed, 0 failed, 0 ignored**. Source SHA256: `8AAA3F7F0D5F632F4B4C398E2EF2C2B30C479DE9C5E096AF2F1C79A2AF4B90F3`. The external harness's dependency setup was updated for the architecture's `cad_values::Vec2` import; no implementation was copied or substituted. This does not bypass the remaining final-library/CLI/UI rebuild gates.


RV-010 fix source recheck: aggregate and per-profile max/RMS, sample counts, curve counts/families, wrapped summary/rows and metric/domain help are now present. Missing/nonfinite/negative metrics show unavailable; zero measured points show unmeasured. No new functional source blocker was identified. Requested strengthening of the painted-text test because identical aggregate/row values cannot independently prove row metric rendering. Also noted a small display-precision edge: fixed four-decimal formatting rounds tiny positive errors to displayed zero; adaptive representation would preserve that distinction. Runtime/foreground checks remain pending the rebuild.


RV-010 follow-up source review now confirms both refinements: two painted profile rows have distinct error/sample values with explicit assertions, and tiny positive errors use scientific notation while exact measured zero remains zero. The previously noted source/test gaps are resolved. This is a source-review result; executed UI tests and final foreground report verification are still required.


### Intermediate rebuilt CLI preflight — PASS, not final qualification

At the primary agent's request, reran the complete prepared synthetic CLI suite against the completed intermediate executable while the final UI/math rebuild was queued. SHA256: `acd1910114b54cbd05b73f54697730b1d5f9927b840446085ff8e8b974f7d6cb`. Process exit 0; all cases passed, including ten old-version fixtures, newly created native colon-endpoint line/spline tangency (DOF 4), explicit arc-end tangency (DOF 1), textured edit/undo/redo, saved regions/staleness, exact CAD deviation/probes, circular/annular sections and expected invalid-input refusals.

Log remains outside Git in the synthetic review workspace as `intermediate-cli-review.log`. No library harness was run while the qualified build rewrote dependencies; no GUI/Cargo was started. This preflight is explicitly intermediate and does not replace the final executable/library and visible UI retests.


## Definitive executable/library retest — PASS for the bounded suite

The primary agent signaled the source-frozen qualified rebuild completed successfully. The reviewer then executed the full prepared CLI suite and recompiled/reran all nine external harnesses against the final optimized dependency artifacts. **Both runners exited 0; no test was skipped.** No Cargo or GUI was started by the reviewer.

| Artifact | SHA256 |
| --- | --- |
| Desktop app | `CAEED126CA8163E848F282A683CC4FA170D71295E001C9AF42664CA467565AC6` |
| Matching CLI | `97662A358B3A269DDB33C66164C03498F407E816B137BE85C1A9BEB70092C766` |

Definitive passes: all ten old-version CLI compatibility cases; new native endpoint/fix/coincident/tangent workflows with expected geometry and DOF; all three actual-source circle math tests; real document migration/native solving/SC roundtrips; selected CAD STEP/XT internal geometry/cavity roundtrips; textured OBJ/native persistence; textured remesh/decimate, material boundary, UV/colour correspondence and exact undo/redo after reopening; saved-region lifecycle/stale refusal; exact CAD probes/coverage and invalid-input refusals; editable circular/annular profiles and preserved hole; actual forced-hardware image/vertex-colour pixel readback on **NVIDIA GeForce RTX 3090**. The private saved copies also pass final-loader attribute integrity; this does not claim that final large-scan edits were rerun by this harness.

The local-only evidence set contains `final-cli-review.log`, `final-library-review.log` and `final-binary-hashes.json`. Runners, synthetic fixtures and all private evidence remain outside Git.

**Still separate:** final foreground Move/body/component/3D interaction, RV-010 report rendering, MCP cutover, and actual final-build large-scan operations/output qualification. Broad outstanding requests retain their acceptance criteria; these tests do not establish native NX writing, general automotive patch networks, associative Move/Parents or complete CAD-system parity.


### RV-010 foreground fix verified on the tested candidate (primary-agent evidence)

The primary agent reports the rebuilt report UI now visibly shows wrapped summary, aggregate and per-profile maximum/RMS, sample counts and actual families; the final row is reachable by scrolling. Backend/UI report values agree: three stations, tolerance 0.05 mm, 53 editable line curves; aggregate maximum 0.04911313415960412 mm and RMS 0.0139475759734937 mm over 3,175 source points; per-station sample counts 827/1297/1051. Undo removes all three generated sketches. This closes the specific reported display defect for desktop SHA256 `CAEED126CA8163E848F282A683CC4FA170D71295E001C9AF42664CA467565AC6`; the subsequent RV-011 fix still requires a new artifact and regression check. Screenshot/details remain local.

### RV-011 — actual 3D Tangent point clicks do not commit (fixed; rebuilt two-click replay passed below)

On that same desktop candidate, primary-agent foreground clicks select exact hover IDs `w1:1` then `w2:0` in the Tangent tool, but no tangent is applied and no actionable error appears. Only two fixed-point constraints remain and freedom stays 9. Reproduction: fixed line `[10,20,10]→[30,20,10]`; spline fit points `[38,28,15],[45,35,20],[55,35,20]`; projection-link tools off, no dimension editor/competing panel. The native CLI endpoint workflow passes, demonstrating why backend checks cannot establish pointer-tool correctness. The UI owner is fixing the route and adding an actual click regression.

Independent source tracing found that endpoint hit-testing depends on the active tool. The source already captures spatial endpoint hits before temporarily taking the tool from application state; the UI owner confirmed that capture predates the failing binary, so it cannot alone establish the cause or fix. Higher viewport/tool-owner gating remains under investigation. A separate source gap was reported: the enhanced project-link `active_entity` helper omits 3D point hits. Source review alone does not close the defect. Retest must use actual pointer clicks with idle 3D-point picking disabled, verify fixed geometry stays fixed, create the expected native tangent and reduce remaining freedom; cover projection-link modes, repeat/cancel and no hidden competing tool state.

**Qualification status:** the earlier definitive core/CLI/library passes remain valid for their recorded artifact hashes and bounded behaviours. They are now pre-RV-011 candidate evidence, not a final whole-application acceptance. A new GUI artifact and targeted/final reruns are required after the fix.


RV-011 root cause was subsequently identified: the per-frame `sketch_tools::drop_gone_picks` validator recognized only planar entities and discarded native wire/endpoint picks before the second click. This explains why single-click Fix works while two-click Tangent loses its first operand. The staged fix retains existing wires and validated indexed endpoints; it also adds active-sketch 3D point handling to enhanced project-link picking. Independent source review confirms the new regression uses real pointer events, both projection modes, idle point selection disabled, four intervening frames, preserved first pick, exact endpoint ownership, fixed-line invariance and DOF 9→4. No remaining critical source issue was established in that fix; application rebuild and actual delayed-click replay are still required. The earlier view-owner hypothesis was tested by the primary agent and did not explain the failure.

A related partial-preselection path was separately flagged for validation before freeze: normal 3D point selection can carry a sketch-qualified ID, while a local native endpoint validator expects a local ID. The UI owner was asked to validate/normalize same-active-sketch references and reject foreign references rather than blindly stripping a prefix. This is a source-derived coverage concern until its test/review result is available.

Primary-agent MCP matched-pair preflight also passed on the pre-RV-011 candidate: proxy initialization and application version both report 0.54.1, application mode is explicit, new command schemas resolve remotely and active document revision matches. No persistent client configuration had been changed at that point; the ephemeral test proxy alone was stopped. Final alias cutover remains a separate check after the UI rebuild.


RV-011 adjacent preselection source review: the UI owner added narrow same-active-sketch normalization with native operand validation, retaining ordinary local IDs and refusing foreign/out-of-range/missing references. The new test uses actual idle pointer selection, verifies the qualified ID, starts Tangent, waits intervening frames, checks the normalized persistent local pick and completes the second pointer click with correct constraint ownership/DOF. Independent source review found no remaining critical issue in these changes. They remain unqualified until rebuilt/executed; previous backend/CLI/GPU hashes and results stay recorded separately.

Primary-agent foreground axis-cue check on the same pre-RV-011 desktop candidate: Axis toggle shows the long red X guide and XY/XZ plane label; a Ctrl press/release while the pointer is inside the viewport cycles to the long green Y guide and XY/YZ label. Holding Shift shows a free-view-plane-through-start cue and a free 3D preview; releasing Shift restores the same Y lock/guide. Screenshots were inspected by the primary agent. This is interaction-preview evidence only: no geometry was committed in that fixture, and the later rebuilt artifact still needs its regression checks. An initial Ctrl motion originated over a panel; the correctly scoped viewport replay passed and does not establish an application defect.

### RV-011 rebuilt artifact and actual delayed-click replay

The reviewer independently recomputed the rebuilt desktop SHA256 as `6E9E33EA2B9BB3222A39D1E3E8AEC2DE8041A4EF77C1C542E91C7341F979ED79`. The matching CLI remains byte-identical at `97662A358B3A269DDB33C66164C03498F407E816B137BE85C1A9BEB70092C766`; its previously executed backend/CLI suite remains applicable. No Cargo or GUI was started by the reviewer.

The primary agent reports actual foreground Tangent clicks now pass in both projection-link modes with a one-second delay between endpoint clicks. Native constraint ownership is line endpoint 1 → spline endpoint 0; the fixed line stays unchanged, the spline starts at `[30,20,10]`, remaining freedom drops 9→4, and Undo restores 9. Private saved documents, result JSON and screenshots preserve that replay outside Git. A strict automation hover wait initially returned stale/empty inspection data; actual pointer replay succeeded, so that wait is not recorded as an application failure.

This closes the original lost-first-pick interaction on the rebuilt artifact based on primary-agent foreground evidence plus independent source/hash review. The adjacent idle-preselection route and other final interaction/report/large-scan checks remain separately pending until their actual results are available; this is not whole-application or backlog completion.

RV-011 adjacent foreground replay exposed a second concrete route gap: while editing a 3D sketch, `sketch3d::click` saved its private point for dragging and consumed the click, bypassing ordinary session selection. Owner-prefix normalization alone therefore could not seed the constraint. The UI owner now publishes the qualified point through the common viewport selection helper, forwarding add/toggle flags and preserving drag handles; the existing actual idle-click regression exercises this interception too. Reviewer source tracing found no duplicate ordinary-selection call. One modifier edge was raised before rebuild: the private selected point must not survive Ctrl-toggle removal and let Delete remove apparently deselected geometry (`delete_selection` consults that private state first). This review concern and the edit-mode preselection fix require resolution/replay before the adjacent path is closed.

Independent follow-up source review confirms the modifier edge was addressed before rebuild: after common selection, an absent endpoint clears private drag/Delete selection and returns without the selected-point hint. The actual-pointer regression now Ctrl-removes the endpoint, asserts both public selection empty and private selected point absent, reselects, then completes preselected Tangent with expected ownership and DOF 4. No remaining critical source issue was identified in the edit-mode publication patch. These are reviewed assertions, not yet an executed or foreground pass on the next artifact.

### RV-012 — shared-plugin Windows test cleanup failure (upstream baseline, proposed test-only fix)

The shared gate reports 108 passing tests and one failure in `folder_reads_confine_paths_resolve_case_and_share_the_import_budgets`. The panic is the final `remove_dir_all(root)` at native/tests.rs:2617, Windows error 32 (a live handle prevents removal); all preceding path-confinement, case-resolution and budget assertions reached completion. Independent `git diff v0.54.1` for this test file, native.rs and folder_access.rs is empty: this code is unchanged from the selected upstream baseline.

Five local State values remain alive at cleanup (`allowed`, `edge`, `importing`, `exhausted`, `cancelled`), each owning a granted `cap_std::Dir`; the importing state owns another source-directory handle. The adjacent granted-folder test explicitly drops its State before deleting its temporary directory. Proposed correction is the same lifecycle discipline here: drop all five states immediately before cleanup, preserving every assertion and the strict cleanup unwrap. No production edit, ignored error, retry, or capability widening is required. This is source/log diagnosis, not an executed corrected test pass; the exact test and shared-crate gate must be rerun after the owner applies the fix.

At the primary agent's explicit request, the reviewer applied and staged only that test lifecycle correction (one comment plus the five-state drop). The resulting diff against upstream v0.54.1 is exactly those two added lines; no production code or assertions changed. No Cargo was started while the primary agent's nextest run was active. Corrected execution is still pending the coordinated shared-gate rerun.

### RV-011 edit-mode preselection and toggle replay passed on the next candidate

Independent disk hashing confirms desktop `BBDADE50DD586A95D097E26D8C13D7A6179BF051DBBC7CF01846CA0B4C59DC2E` and still-unchanged CLI `97662A358B3A269DDB33C66164C03498F407E816B137BE85C1A9BEB70092C766`. The primary agent reports actual edit-mode idle endpoint selection, Ctrl-toggle off, Delete preserving both wires, reselection, starting Tangent, waiting 1.2 seconds and clicking the spline start now succeeds.

The reviewer read the local result JSON without modifying it. It independently records qualified selection `1:w1:1`, empty selection after toggle, a solved native CurveTangent with correct endpoint ownership, fixed line endpoints `[10,20,10]` and `[30,20,10]`, matching spline start `[30,20,10]`, no failing constraints and spatial DOF 4. The Delete-preserves-two-wires action is primary-agent foreground evidence; the result document records the final two wires. No GUI/Cargo was started by the reviewer. Private artifacts remain outside Git.

This closes the adjacent edit-mode publication and Ctrl-toggle concern for the tested candidate. A further final release is planned for separate core lint/registry changes, so this evidence must remain tied to this hash and relevant interactions must be replayed or explicitly covered by the next artifact's regression gates.

### FR-001 repeated large-scan delete timing correction — subsecond goal not established

On desktop `BBDADE50DD586A95D097E26D8C13D7A6179BF051DBBC7CF01846CA0B4C59DC2E`, the primary agent reports three actual closed-lasso Delete/Undo repetitions on the private 900,255-facet scan. Each deletion removes 21,221 facets (879,034 remain) and Undo restores 900,255. The reviewer independently read the saved result JSON: every edited result has zero degenerate triangles, nonmanifold edges and winding conflicts.

| Trial | Delete through observed changed model (s) | Undo command (s) |
| --- | --- | --- |
| 1 | 1.415029 | 0.996944 |
| 2 | 1.168859 | 0.903092 |
| 3 | 1.216734 | 0.906723 |

Delete timings include 0.24 seconds of helper dwell and the inspect/poll path; release/CI compilation was concurrent. Median observed delete duration is approximately 1.217 seconds, Undo command approximately 0.907 seconds, for only three trials. These are not instrumented selection-to-presented-frame measurements, and **the subsecond repeated-visible-edit target is not established**. Do not subtract overhead and claim that target passed. Earlier click-return timings in this log ended before asynchronous Apply completed; they are superseded for performance acceptance by this changed-model evidence. Functional deletion/topology/undo evidence remains distinct from the unfinished speed target.

### Unified Move body/component closed-loop foreground evidence

The primary agent reports the same actual viewport process passed for bodies and components on the BBDADE candidate: zero pending offsets → handles-only → click local X → choose a reference top face → no geometry command → disable handles-only → click X and enter 7 mm. The reoriented local X correctly maps to world Z. Apply retains the tool; Cancel preserves the applied result; one Undo restores the starting position. A pending translation from before handles-only is intentionally frozen rather than erased when that option is toggled; that behaviour was not classified as a defect.

The reviewer independently read both saved result JSON files. Both report a closed 1,000 mm³ box with centre of mass approximately `[5,5,12]` and bounds Z=7..17 after movement. The component preview explicitly targets occurrence/path 2, translates world `[0,0,7]`, then captures component position. Its Undo data restores centre of mass `[5,5,5]` and Z=0..10. Apply-open and Cancel-preserves flags are true in both records; the body's Undo-restored flag is true. These checks qualify the bounded face-axis/local-distance workflow, not all nested component/parent or snapping cases. Orange cone/circle markers, virtual corners and representative replay on the forthcoming final artifact remain separate pending checks.

### New foreground large-scan outputs — independent attribute integrity PASS

At the primary agent's request, the reviewer reran the existing actual-IO read-only integrity executable against three newly saved baseline/remesh/decimate copies from the BBDADE foreground session, rather than rereading earlier provisional edit outputs. Facet counts are 3,609,748 / 2,492,267 / 1,246,135. Every result retains matching per-corner UV and per-triangle material cardinalities, finite geometry/UVs, valid geometry/material indices, the complete exact two-material records and the identical embedded JPEG bytes, MIME and factors. The baseline has no vertex-colour rows and neither result invents or silently drops them. The image remains 3,501,806 encoded bytes. SHA256 checks before and after prove all three source files unchanged.

No Cargo, GUI, implementation replacement or dependency rebuild was performed. External hardlink aliases supplied the existing harness's fixed filenames, and the executable only read them. Paths, hashes, assets and logs remain private outside Git. This proves attribute persistence and exact assets on actual new foreground outputs; it does not independently measure texture distortion or every remeshed seam geometrically. The smaller synthetic seam-boundary/UV correspondence test remains the quantitative bounded seam test.

Primary-agent operation evidence: actual remesh Apply at 2 mm reaches the changed model in 6.231 s; decimate retaining 50% takes 7.545 s. Apply stays open and Undo/Redo restore expected counts. Both report zero invalid/nonmanifold/winding errors; boundary-edge count changes 20,072→20,113, so the result is not asserted to have identical boundary topology. The primary agent inspected foreground photographs, grille detail and colours in screenshots. These edits ran on BBDADE while the next metadata/lint release build was compiling; the new final artifact still needs the coordinated qualification checks.

## Latest matching-pair independent runtime rerun — bounded PASS

After the registry/lint release completed and the primary agent switched the single GUI, the reviewer independently hashed the new desktop as `9DA00A3EAEC219256D36B523ACA75560A5E20587EF2607571AD610E82BC57612` and CLI as `BE96E7505D0D8E8A58C65BBBF45E6441AB9BF21FA86B294C5B586C0FB2C21B82`.

The complete prepared CLI suite passed again (exit 0), including ten old-version fixtures, native line/spline and arc tangency, textured remesh/decimate plus exact undo/redo, named-region lifecycle and explicit stale refusal, CAD deviation/probes/coverage, expected invalid-input refusals and editable circular/annular sections. All nine external actual-source/library harnesses were rebuilt against the stable optimized dependencies and passed (runner exit 0, no ignored test). This includes the three circle-fit math tests, legacy migration/native solves/native container roundtrips, selected-body STEP/XT closed-solid/cavity checks, textured import/persistence/export, material-seam and UV/colour edit checks, profile circles/holes and genuine forced-hardware RTX 3090 texture/vertex-colour pixel readback.

The rebuilt private attribute executable also separately passed on the three NEW foreground scan outputs, with exact full material/image preservation and valid finite per-corner attributes; source hashes remain unchanged. The standard runner's earlier private output checks are not substituted for that separate new-output run. Local-only logs are `latest-cli-review.log`, `latest-library-review.log`, `latest-binary-hashes.json` and `latest-private-bmw-new-final-attributes-result.txt`.

The reviewer additionally read the primary agent's latest-artifact saved 3D result: native tangency has correct ownership, unchanged fixed line, coincident spline start, solved DOF 4 and no failing constraints. Latest-artifact Move records separately show both body/component world-Z 7 mm movement, closed 1,000 mm³ geometry, Apply-open, Cancel-preserves and Undo-restores flags; component targeting remains occurrence/path 2. These are read-only result checks supporting the primary agent's actual foreground interaction evidence, not reviewer-operated GUI tests.

No Cargo or GUI was started by the reviewer. Shared repository gates remain primary-agent-owned and pending their full result. This bounded pass does not establish every unfinished request, native NX writing, subsecond presented-frame edits, arbitrary automotive patch networks, all nested assembly semantics or independent NX interoperability. Full-request acceptance remains open.

### Exact latest-artifact large-scan replay and MCP cutover

The primary agent reran actual global-remesh/decimate Apply on desktop `9DA00A3EAEC219256D36B523ACA75560A5E20587EF2607571AD610E82BC57612`, creating two further new outputs. The reviewer read the operation JSON and reran only the existing latest-library attribute executable against those NEW outputs and their baseline. Counts 3,609,748→2,492,267→1,246,135, exact full material/image bytes, finite geometry/UVs, matching attribute cardinalities and valid indices all pass; original file SHA256 values are identical before/after verification. This now qualifies actual edits from the same latest artifact, rather than relying on earlier-candidate edit outputs. No full suite, Cargo or GUI was started again.

The saved operation JSON reports 7.616756 s remesh and 8.634645 s decimate to changed-model observation under concurrent CI compilation. Both have zero degenerate/nonmanifold/winding errors; remesh/decimate outputs have 20,113 boundary edges. Primary agent reports Apply remains open and actual Undo/Redo restore expected counts. The remesh report retains 38,243 appearance-pinned vertices; its mean-quality metric decreases 0.869→0.811, so no blanket triangle-quality improvement is claimed. Reported vertex-motion bounds (approximately 1.599 mm remesh and 4.162 mm decimate) are not independently measured scan-to-result surface deviations. The previous seam/distortion qualification limits remain.

The latest-artifact Move JSON read previously records body/component target-scoped world-Z 7 mm results, volume preservation, Apply-open, Cancel-preserves and Undo-restores. Primary agent also reports both MCP aliases and the launcher now point to the backed-up new matching pair and the launcher test exits 0 with one GUI. Reviewer read the new matched-pair smoke JSON: proxy initialize and application version both report 0.54.1, application mode is explicit. Artifact hashes above identify the tested binaries; the reported commit string alone is insufficient provenance for this merged working tree. Existing running Codex clients were not reloaded: persistent configuration applies on their next reconnect, so current clients are not claimed to all expose refreshed metadata yet. Backup and detailed private operation/MCP evidence stay outside Git.

### Latest-artifact exact isolate and selected export checks

Reviewer read the latest Doorbell Isolate result: 21,221 facets retained from 900,255, zero degenerate/nonmanifold/winding errors; Undo restores 900,255 and the named region is valid. Observed changed-model time is 0.596635 s for this one action after waiting for asynchronous selection. This one isolate observation is not a repeated-delete or displayed-frame performance pass.

The selected-export dialog/result JSON independently confirms Enclosure-only CAD bodies, `x_t`/`step` formats and successful backend writes while the reference scan stays present. The primary agent reports actual GUI reopening of each output as one closed CAD body, two shells and volume approximately 21,769.3545537503 mm³. **The OS save picker itself was not driven:** UI-generated selected-body parameters were executed programmatically with private output paths. Do not report this as a complete native-save-dialog test. Independent IO roundtrip fixtures elsewhere remain complementary evidence rather than commercial NX interoperability.

### Export title inspection correction — no application defect established

The initial raw `ui.inspect` title keys were incorrectly classified as an open localization defect. `report_title` returns the untranslated key for automation, while the actual panel translates it. The reviewer independently viewed the latest native screenshot crop and confirmed the readable **Export Parasolid** heading. This is a reporting/paint distinction, not an open RV-013 application defect; no production fix or rebuild is required for it. The previous classification is withdrawn.

Reviewer also independently read the correctly named latest selected-export roundtrip JSON: both XT and STEP reopen as one closed body with two kernel shells, matching bounds and volumes 21,769.354553750276 and 21,769.35455375058 mm³ respectively. This corroborates the recorded GUI reimport measurements without expanding coverage to the untested OS picker or commercial NX.

### RV-014 — mesh-only Insert Design lost in the new exact-record route (fix staged, runtime pending)

The expanded independent CLI check found a real lost custom capability on BE96: inserting the public textured 288-facet native scan as a component fails with “the design has no solid bodies to link.” The retained custom linked-scan tests alone had not established a pass. Source tracing found the new exact-BRep packaging guard rejects mesh-only sources and the normal native import helper refuses an empty CAD list.

At the primary agent's explicit request, the reviewer took ownership of this narrow production correction in `component_link.rs`: accept sources with scan bodies; create a valid empty native-record Import anchor for mesh-only links; retain the nonempty exact-solid/lump/paint path unchanged. The companion MeshImport stores every source mesh placement in the linked parent's frame, avoiding primary-only loss of repeated scan instances. CAD tree body slots remain unchanged. Added a rotated repeated mixed scan/solid regression with exact native solid volume, authored appearance, destination placement, save/reopen and Undo/Redo, beside existing mesh-only/update/relink/parent-transform coverage. The core agent independently reviewed and approved the patch's source/cache/evaluation semantics; runtime retest and a rebuilt pair remain required. Scans are rigid snapshots within the linked parent; flexible internal scan-child articulation is not claimed.

### Expanded assembly exchange evidence and XT hierarchy limitation

Fresh matching CLI recipes created two named definitions with three occurrences: a rotated repeated plate and a distinct box. Actual current engine/IO geometry verification passes native save/reopen, movement Undo/Redo, expected placed bounds and total volume 54 mm³. STEP reimport passes three closed bodies, exact placements/volumes and preserved product/instance names and tree, with no warnings.

XT reimport passes three closed bodies with correct placed bounds/volumes, but the current reader presents all body names as the root and a flat root-only tree. The written XT contains the named occurrence/assembly records. Therefore the new check does **not** qualify XT hierarchy/name roundtrip or separate-part import into NX; it establishes geometry preservation plus a reader/interoperability acceptance gap, not yet a proven writer-format defect. No commercial CAD was driven. Initial external harness failures from an assumed occurrence ID, root-component count and unmatched serde feature artifacts were corrected as harness issues; they are not product defects.

### Protected textured decimation test contract correction (test-only, runtime pending)

A broad gate fails the retained document test's `target_limited` assertion on its two-facet chart fixture. Source inspection shows the reducer explicitly accepts target+1 triangles; target 1 with two source facets makes no contraction and is not reported limited. The appearance equality still holds. At the primary agent's request, only that test was corrected to assert requested 1/achieved 2/not-limited, retaining the exact appearance check. A genuine four-facet protected two-quad case now requires requested 2/achieved 4/limited, full authored attribute equality and shared image/material assets. No algorithm, tolerance or appearance-preservation rule was changed. Coordinated execution is pending.

### Point-cloud copy regression test migrated to native blob persistence

Reviewer directly reproduced `independent_embedded_clouds_keep_their_positions_filters_and_undo` using the existing CI engine test executable, without Cargo. All earlier copy, transformed-coordinate, filters, revision refusal, snippet and visibility assertions pass; failure occurs at the custom test's plain `Document::to_json/from_json` payload comparison. Upstream `Points::Serialize` now deliberately emits an empty placeholder: point arrays are native container blobs. Thus the old test used the wrong persistence contract.

At the primary agent's request the reviewer staged a test-only correction in `cloud_copy.rs`: actual native container write/read replaces that plain JSON roundtrip. Full cloud equality remains required, with additional reopened world-point/filter equality, and all original copy/filter/undo assertions remain. No production cloud logic, serialization implementation or appearance requirement changed. Corrected execution awaits the coordinated test rebuild. The original reproduction log stays outside Git; it is a failing-before result, not a pass.

### Three mesh-conversion test contracts updated; legacy placement coverage retained

The primary agent assigned three broad-suite failures in `tests/mesh_convert.rs`. Only test code changed. Workflow inventory now correctly expects the implemented CAD-deviation capability to be available, retaining all revision/document nonmutation assertions. The unsupported-file fixture now uses a genuinely unknown extension; malformed supported XT/XB/PRT inputs separately must reach the actual readers. Reviewer CLI checks confirm Parasolid parse diagnostics and the PRT reader's unrecognised-content diagnostic, rather than an unsupported-extension fallback.

The region-placement test wrote a legacy body-offset map into a root-only document. Independent `git show 923475727c` confirms the original fork already returned raw model state when no occurrences exist, exactly as the new code does: that fixture never established intended moved geometry in the old version either. The canonical test now uses actual body-to-component transfer and occurrence movement, with hand-derived rotated world bounds, unchanged source mesh arrays, valid exact facet membership, native save/reopen and Undo assertions. A separate simulated legacy-format-55 fixture retains a valid carrier plus old body-offset map and requires exact moved geometry, arrays, region membership, native reopen and subsequent move/Undo preservation. Thus legacy compatibility coverage was added rather than hidden by replacing the fixture. No new production placement behavior was invented. Rebuilt test execution remains pending.

### RV-014 intermediate runtime retest — PASS, not the final frozen artifact

The primary agent supplied a coherent intermediate optimized artifact set after the scan-link fix. Reviewer copied the matching CLI and available native DLL bundle outside Git; CLI SHA256 is `45381C773971115E301675B7E9375362BF73AF6908BDC9903778A1E34DB0FFA0`. Fresh CLI insertion of the public textured mesh-only native scan and Undo now pass, where BE96 refused it. Three retained/new test functions were compiled outside Git against the actual updated optimized engine/IO libraries: mesh-only and mixed texture/update/relink/save/reopen/undo lifecycle, repeated rotated mixed scan/solid placement, and source-plus-destination-parent transforms exactly once. **3 passed, 0 failed, 0 ignored.** No production implementation was copied or substituted; the external wrapper runs the actual public Session routes. Core source review is separately recorded. Later schema/UI fixes are not all in this intermediate pair, so a final coordinated rebuild/rerun is still required.

### Additional actual UI-route defects and Windows folder identity correction (staged, retest pending)

Direct execution of the existing CI UI tests reproduced four failures. Source tracing confirms three actual carryover defects: CAD export's newly added body picker bypassed the shared filename fallback (single-body design offered body name instead of design name); Import/Export lacked its toolbar-tab icon; the toast renderer returned early when ordinary status was absent, ignoring a pending persistent file notice. At the primary agent's request, staged narrow fixes use the shared filename default, provide the export icon and include pending notices in the idle guard. Existing filename/picker/icon/sticky-notification assertions remain intact.

The importer-tab test also needed to authorize its own fixture folder in the actual user preference, because UI synchronization owns the session grant list. Independently, Windows canonical paths used a verbatim local-drive prefix while targets and design folders kept lexical drive spellings, so valid local grants and own-folder reads could be refused. The primary agent authorized a narrow production correction in `design_link.rs`: normalize only `VerbatimDisk` representation via the existing helper for target, real-file and design-folder comparisons. Network/device prefixes and all consent, realpath and symlink checks remain. Added Windows tests for lexical/canonical inside-grant acceptance, outside-sibling refusal, own-folder acceptance and unchanged UNC/device spellings. No security bypass or weakened assertion was introduced. Core independent source review and coordinated runtime gates remain required.

### Arabic/Hebrew carryover localization completed in source

Reviewer added single-language pending catalog files with 446 Arabic and 445 Hebrew translations, covering the assigned missing CAD labels/help and corrected workflow deviation capability text. Independent script checks require exact assigned key sets, preserved placeholders, no duplicate existing keys, native language script in every entry, no cross-language script contamination and no identical-English filler; all pass. The English workflow text now correctly describes sampled exact CAD checks and probes while keeping continuous deviation mapping unfinished. Catalog compilation/complete-language gates remain part of the primary agent's next build; source validation alone is not a runtime localization pass.

Windows folder-identity source separation: the core agent independently approved the narrow `VerbatimDisk` normalization, real-file canonicalization order, unchanged network/device and permission checks, and meaningful inside/outside/own-folder fixtures. This approval does not replace execution of the corrected Windows cases on the rebuilt engine.

At the primary agent's request, reviewer also completed the remaining fork-only German/Korean translations after the primary agent's first batch: 363 German and 362 Korean entries in a separate pending file. Missing keys were recomputed from current merged catalogs and restricted to the fork's English delta, avoiding unrelated upstream partial-language gaps. Placeholder, duplicate-key and English-filler checks pass; Korean entries all contain Korean text. Existing batch 1 remains unchanged. All four reviewer-owned locale batches are staged; runtime catalog gates are still primary-agent-owned.


### Geometry layer carryover correction — source frozen, rebuilt execution pending

At the primary agent's direction, reviewer moved the engine's new scan geometry into the neutral solidcore `scan_edit_geometry` API: plane/cylinder fits, eigensystem, fine/coarse/landmark/datum alignment, 3D line fillet, cutting frames, source/display facet mapping, lasso/hidden-occluder tests, facet picks and edits, attribute interpolation, automatic section stations and contour preparation, scan-surface sampling, cloud extraction/slab projection, and selected-patch compaction. Engine wrappers retain document ownership, commands, reports, revision checks and history. Geometry buffers cross the boundary through shared Arcs; edited buffers are committed only after success. The geom closest-triangle primitive now delegates to the same neutral implementation rather than keeping duplicate math.

The relocation preserves original algorithms, thresholds, ordering and source endpoint IDs; it does not certify new fitting accuracy or remove unsupported photographic point-cloud baking/colored edge-flip refusals. Four numeric actual-source rustc tests passed before the neutral scan-buffer portion was added. Three further source regressions now require source/display facet identity and hidden-layer selection, independent UV interpolation plus unchanged source buffers, and disconnected equal-coordinate contour endpoints with analytic errors and area samples. These additions await the coordinated rebuilt test run. Parsing/rustfmt alone is not a runtime pass. The initial cohort compile found two Rust-2024 let chains in the Rust-2021 kernel; both were rewritten without changing behavior or the crate edition.

First-suite failure audit also identified a Windows-only test-contract error: `Pin.sc.exists()` necessarily finds the intentionally retained `PIN.sc` on a case-insensitive filesystem. The narrow test correction inspects actual directory-entry spelling and requires the sole original `PIN.sc`, retains its exact canary bytes, and still requires the exporter to refuse the clash. No overwrite policy changed. Current source registry census finds no duplicate literal command IDs; both registry tests still require rebuilt execution. The old OpenUSD validator failure was the missing Python launcher (exit 9009); the primary agent reports the exact validator test passes with the explicit supported interpreter, without an exporter source change.


Standalone-kernel safety follow-up: the outer app-workspace Clippy invocation did not enforce all standalone solidcore restrictions on dependencies. The team therefore invoked the actual solidcore manifest, which exposed checked-index, deterministic-math routing and minimum-Rust-version issues. No allow attribute or new ledger exception was used. Reviewer replaced input-derived indexing in fitting/alignment/facet/section/cloud code with explicit checked accesses and preserved operation order; the core agent owns the remaining raster and buffer-cast safety. Neutral Jacobi/simplifier APIs now propagate explicit refusal results, with all owning command callers adapted. The reviewer also corrected 44 diagnostics in existing fork core modules using the central deterministic math API, checked snap-frame axes and structural lint corrections. All require fresh coherent compilation and regression execution; successful prior desktop tests do not cover this later cohort.

Independent source review of the primary agent's cleanup, appearance, display remapping, remesh adapter and circular contour safety changes found no new geometric fallback or changed tolerance. Circle elimination retains last-on-tie pivot selection; cleanup keeps union-by-size and largest-island tie behavior; smoothing retains per-coordinate accumulation order; authored channels preserve independent corner seams and shared image/material storage. This is a source-review approval, not numerical or scan runtime qualification of the new build. A private machine-readable first-suite checklist covers all 39 non-known engine/sketch failures in the supplied deduplicated census, each with its source correction or environment/fixture derivation and rebuilt-rerun status.


The reviewer subsequently accepted the UI agent's complete checked-index scan-repair handoff after comparison with the original document implementation. Oriented facet swaps, per-corner normal transport/sign correction, sorted boundary traversal, nested-hole refusal and ear clipping retain their order and tolerances. The reviewer corrected one subtle predicate mismatch: breaking a blocked-ear test on `orient < -epsilon` was not equivalent to the original `all(orient >= -epsilon)` for NaN; the checked path now preserves the original positive comparison's semantics. Source review is complete and staged; fresh standalone checks and actual repair regressions are still required.


### Frozen native panic-site proof audit — PASS, bounded to the stated obligations

Reviewer independently compared the current panic-site table against exact `v0.54.1`: all 1,287 original rows, their full text and relative order remain unchanged, including all 254 open rows. Exactly 18 rows were added, each `proven` with an individual structural argument and literal source match; no new open exemption or blanket function allowance was introduced. Reviewed obligations are fixed three-corner swaps, literal nonzero ceiling divisors, bounded nonempty KD split, constant 128 raster stripes, closed-contour cyclic indices/rotation, guarded station sampling, the circle's minimum ring length, positive sampling step, and removal at an index from an unchanged loop. All 1,182 source files in the resolved checker capture still match their recorded SHA-256 hashes. The resolved checker reports success; the private independent audit records the same bounded result. This proves the listed calls cannot panic under those guards; it does not substitute for final numerical, UI or scan-operation regression tests.


### Fast frozen-source numerical feedback — 20/20 PASS, prior base services explicitly bounded

While the full standalone kernel and final desktop/CLI artifacts compile, reviewer copied 13 current query-module source files byte-for-byte with their complete nested folder layout into a private external harness and recorded SHA-256 hashes. The harness compiles and runs actual `scan_edit`, `scan_edit_geometry`, `scan_profile` and `manipulation_geometry` code, using the previous optimized kernel only for unchanged Vec3, central math services and the existing scan-remesh engine. It links current standalone cad-values/bytemuck/rayon artifacts. This is **not** final app or full-kernel qualification.

All 15 source tests and five additional external analytic references pass. Covered source tests include translated plane/cylinder/fillet, rigid alignment, hidden-layer/source-ID lasso, independent UV subdivision, disconnected section endpoints, manipulator frame/ring/closest-facet/mask behavior and material-corner transfer. References check exact circle/chord fitting with outlier/noncircle refusal, duplicate welding with independent UV seams and pinned boundary smoothing, a missing cube side capped into exactly 12 consistently oriented triangles, and a reversed facet repaired before the same cap. Logs and all source/base-library fingerprints remain outside Git.

The first source-test run passed 14/15: the reviewer's newly added surface-sampling assertion incorrectly demanded exact binary equality to z=2. At the primary agent's authorization, **only that new assertion** now uses a derived floating-point enclosure: the three nonnegative barycentric terms have total absolute magnitude at most 2 and at most seven rounded weight/sum operations, giving absolute error at most `2*gamma_7`, with unit roundoff EPSILON/2. Sample count, source endpoint IDs, fitting errors and full coordinate-domain assertions remain. No production sampling algorithm or older assertion changed. The changed test bytes require the primary agent's new frozen panic-check capture; the earlier 1,182-file capture is not claimed to cover those changed bytes.


### Final C90896ED / B8D05081 cohort — independent bounded CLI/API/IO/GPU rerun PASS

The completed immutable candidate pair has desktop SHA-256 `B8D050819C4B6D5333FDF1AFFDBEB14874EDA74A2E532A2E35E624AC2C3B7D33` and CLI `C90896ED49AE7F16675ADC8BAB8B60F0E873D7A59C3153822A7E8AC05DF43959`; reviewer verified both against the pinned files. The target/release CLI exactly matches the pinned CLI. Reviewer selected the final **target/release/deps** libraries rather than the older target/optimized artifacts, and recorded source, executable and every explicitly linked library hash per case in a private isolated output directory.

The full bounded synthetic CLI suite exits zero: legacy nine relation fixtures plus spline migration/native reopen/unchanged geometry and IDs, new endpoint tangent cases with expected DOF 4/1, textured grid remesh/decimate with Undo/Redo, persistent named-region lifecycle/stale/reopen, exact CAD probes/coverage and invalid-input refusal, and circle/annulus section creation plus Undo.

All nine final library/API harnesses pass: three actual circular-profile tests; nine full-document native migration/solve/roundtrips; nine native-container roundtrips; eight selected STEP/XT solid and one/two-cavity roundtrips; authored OBJ/SC/OBJ appearance exchange; edited texture/seam/color/native Undo/Redo verification; editable circle/annulus section persistence; actual RTX 3090 offscreen textured rendering with expected pixel readback; and read-only BMW qualification-copy loading/evaluation. The synthetic remesh changes 288 to 576 facets and decimation to 144, with exact material/image bytes, UV/color interpolation, no cross-material-seam facets, unchanged total area and exact native Undo/Redo.

The final reader/evaluator loads the pre-existing BMW baseline/remesh/decimate qualification copies at 3,609,748 / 2,492,267 / 1,246,135 facets. Each has complete finite UV/material facet channels, valid finite geometry, the same two materials and exact shared JPEG payload/MIME of 3,501,806 bytes. Source and result copies originally have no vertex-color channel; zero remains zero. The three private source-file SHA-256 values are unchanged before/after this read-only check. This validates final loading and attributes on those earlier operation results; it does **not** claim these harnesses performed new BMW operations or foreground testing.

No GUI, active MCP port or user document was controlled/modified by this rerun. Separate final foreground checks remain primary-agent-owned. Native NX writing, XT hierarchy/separate-NX-part acceptance and the entire unfinished request backlog are not certified by these bounded checks. All detailed logs, artifact fingerprints and the bounded verdict remain outside Git under `SolidCraftBuild/independent-review-0541/final-C90896ED-20261203`.


### Scoped nested capture fix — independent pinned CLI qualification PASS; snapshot limitation retained

The later capture-fix CLI SHA-256 is `FDE34FADAF376A1C4714EE1B1BDD63631D57643ABFECA9340207B64F54668460`. Reviewer tested only its changed scoped-capture behavior through isolated explicitly headless MCP subprocesses, without `--connect`, GUI access or user documents. Unchanged full suites were not needlessly repeated.

For a nested parent rotated 90 degrees with a selected child's parameterized world-X `gap=7 mm` move, scoped child capture keeps world origin [7,0,0] and leaves only the parent pending. Changing gap to 9 produces [9,0,0]; parameter Undo, capture Undo and Redo preserve the intended pose/pending selections. Native save correctly refuses the still-uncaptured parent. After explicitly capturing that parent, public save/reopen preserves the child's three ordinary local capture steps and the `gap` expression; reopened parameter editing and Undo pass.

The mixed selected/unselected pending-ancestor case explicitly refuses parameterized world capture with actionable Capture All/capture-ancestors-first guidance. Public component/parameter state and world pose remain identical, and an independent sentinel Undo/Redo check confirms the failed capture added no history step. Capture All succeeds with both gap and turn expressions retained. The established numeric-only mixed-scope path also preserves the world pose while leaving the unselected grandparent pending. Private internal expansion-limit coverage belongs to the UI agent's release-library tests; reviewer does not claim a public CLI route to that internal batch size.

The snapshot-parent limitation is observable and remains explicit: after reopen, changing the saved parent angle from 90 to 60 degrees rotates the child's localized relationship to [6.06217782649107,-3.5000000000000004,0] for gap=7, matching the hand-derived [7*sin(60),-7*cos(60),0]. The captured move preserves expressions against the parent frame sampled at capture time; it is not a continuously associative global-direction constraint. This does not complete the broader associative-move backlog.

Read-only source review also approves the subsequent narrow triad-priority fix: gizmo hit testing precedes inferred geometry picking regardless of default inference state, retaining armed requests/cache while clearing only transient marker hover. Automatic targets remain enabled away from the triad. The new regression covers both bodies/components, a cached real midpoint overlapping an arrow, delayed native pointer events, no unsolicited translation, armed face alignment, floating distance and a separately clickable inferred marker. Runtime qualification of that later UI artifact remains primary/UI-agent-owned and is not implied by this source approval. Detailed capture RPC logs, native test files and hashes remain outside Git.


### Priority-fix rebuild preparation — read-only lint-equivalence review

Reviewer inspected the narrow IO/engine lint changes while the later manipulator-priority build runs. No pre-lint source snapshot was captured, so this is structural source review against the preserved diagnostic excerpts, not a byte-pair equivalence proof. Appearance decoding still consumes the same little-endian 24/12/4-byte groups after checked header/offset validation. Import hydration's if-let/guarded-match rewrites retain branch/error order; OBJ diffuse guards retain shape/finite/range validation and transparency's lazy chain consumes its value only for an active valid material. XT ellipse intervals shift only under the same radius ordering. Bounds enumeration walks the same XYZ order; cloud snippet range slicing walks the same validated inclusive indices and filters; healing counts the same three-index face groups. The three moved inspect handlers remain module-level functions without changed formulas or captured state. No new finding required a production edit.

Focused final-artifact checks are prepared for authored appearance/blob/container exchange, noncontiguous colored-cloud snippets with filters and native persistence, healing topology/report counts and Undo/Redo, and nested scoped capture with the known snapshot-parent limitation. Arrow-overlap runtime remains on the actual new UI path; an old cohort is not expected to pass the new regression. These prepared checks are not recorded as runtime passes before the final immutable pin is supplied.


### Priority-fix CLI B0C067D5 focused runtime — bounded passes; canonical revision defect OPEN

The immutable priority-fix CLI SHA-256 is `B0C067D5803596943550F9BA5888EC3DD3E3BEE727563E0ACAE13384DF4483D3`. Focused headless rechecks pass nested capture/native reopen/parameters/Undo/refusal with the same snapshot-parent limitation; authored OBJ→SC→OBJ attribute and valid PNG byte preservation; actual appearance-blob codec roundtrip plus truncation/count/overflow/trailing-byte refusal; and healing/native persistence. The heal fixture starts with 11 facets including a duplicate/reversed source facet and ends with 12 after one removal, one orientation repair and two caps, with no remaining boundary, nonmanifold, winding or degenerate defects. Native reopen, Undo and Redo retain the expected topology.

A real migration defect was discovered rather than waived: `document.revision` returns the public design token, while the custom snippet gate compares raw `Session.revision`. Passing the freshly reported public token to `pointcloud.copy_snippet` therefore rejects an otherwise valid selection as stale. The core agent owns the canonical-revision correction and UI-caller review. This remains **open** until the fixed public token succeeds on the rebuilt artifact and stale tokens are still refused.

The changed inclusive-range loop separately passes bounded coverage using the raw revision calibrated only inside the isolated synthetic session: selected ranges [[0,0],[2,3]] with an X filter produce two ordered points [0,0,0] and [0,2,0], exact red/yellow RGB, unchanged original filters, cleared snippet filters, valid native save/reopen and Undo/Redo. Invalid ranges and stale raw revisions refuse without insertion. That bounded raw-revision result does not qualify the broken public revision contract. Logs, scripts and source/library fingerprints remain private. No old cohort was used to claim the new arrow-priority regression passes.


### Canonical selection-revision repair — independent source approval; runtime pending

The B0C067D5 public-token failure is treated as a migration defect. Reviewer independently approved the staged engine correction: both mutable `design_revision` and read-only `followed_revision` use the same exact document-pointer, visibility and pending-placement validity predicate. The six scan-selection guards compare only the canonical public token before document mutation; fresh surface-fit ranges require a token. Persisted refitting retains its intentional tokenless recipe only through the private replacement path after existing source-identity and selected-patch fingerprint validation. Region reply and workflow revisions use the canonical domain. No raw-token compatibility fallback was added.

The UI continues using its raw revision solely as a local mask/cache stamp. Immutable payload generation first validates the mask, then requires a ready canonical token; an unready token explicitly refuses rather than falling back or omitting the guard. Mutable command start and pre-paint orchestration prime that token. Region save shares this serializer, and recall validates its canonical reply before restoring a local mask stamp. Source regressions deliberately separate the two revision domains and check actual 4-to-3-facet deletion plus Undo, unready/stale refusal, copy/fit payloads and saved-region recall. Engine regressions also assert unchanged document, pending state and Undo length for invalid tokens, replaced equal-valued documents and pending/visibility invalidation. These are source/test-assertion reviews only until the rebuilt artifact is executed. The runtime defect remains open pending that rerun.


### D6CF10B6 foreground BMW outputs — independent read-only appearance verification PASS

Reviewer ran the existing statically linked final-C908 native reader against the primary agent's new D6CF10B6 foreground baseline/remesh/decimate native copies, without relinking, Cargo, GUI access or changes to those files. Counts are 3,609,748 / 2,492,267 / 1,246,135 facets. All three have full UV/material facet channels, finite coordinates/UVs and valid geometry/material indices. Their complete two-material definitions, factors and single JPEG payload/MIME are exactly equal, including all 3,501,806 encoded image bytes. The source has no corner-color channel, and both edited copies likewise retain zero rows. Original file SHA-256 values remain unchanged before/after verification. Reader executable hash, input hashes and output log are recorded privately under `independent-review-0541/bmw-priority-D6CF10B6`. These are new foreground operation outputs checked with the previously qualified reader; this does not certify the upcoming canonical-revision artifact or repeat the primary agent's pointer interactions.


### D6CF10B6 selected PSU CAD exports — independent roundtrip PASS with XT warning retained

The primary agent's exact selected-body export parameters contain only Enclosure despite the additional selected reference scan. Reviewer opened the two new exported files through isolated pinned-B0 headless readers: both XT and STEP produce one closed body with two shells. Their volumes are 21,769.354553750276 and 21,769.35455375058 mm³, within 1e-7 mm³ of the expected value. Both bounds match [-46.8,-21.685,0] to [46.8,21.685,23.63] within 1e-10 mm. Input hashes remain unchanged. The XT reader reports two repaired edge-to-surface gaps up to 3.382e-5 mm and native-metadata translation warnings; these warnings are retained in the evidence and are not described as lossless exchange. STEP reports no warnings. This verifies the resulting selected CAD files, without claiming the OS save picker was operated or native NX acceptance. Private evidence is under `independent-review-0541/psu-priority-D6CF10B6`.


### Canonical revision CLI 33FC5134 — public contract defect CLOSED by independent runtime

Reviewer verified immutable CLI SHA-256 `33FC51341F0A173C6DE77AEE5185A65004CA7679DDE55D0DE1C85CD91514862B` and ran isolated headless public-API cases. All six affected commands—delete/isolate facets, copy facet cloud, save region, copy point-cloud snippet and fresh ranged surface fitting—accept the token returned directly by `document.revision`. Raw `document.inspect` counters and omitted tokens refuse without document changes; sentinel Undo proves those failures add no history. Applying each valid edit invalidates its old token; stale retries refuse atomically and Undo/Redo pass. A token from an earlier open document also refuses after reopening equal geometry. Saved-region replies match the current public token.

A bounded 128-facet planar fit saves/reopens natively, then its source/fingerprint-verified persisted recipe refits successfully to a 4-by-4 freeform sheet without requiring an ephemeral old selection token. The original colored-cloud failure is separately replayed using the public token directly: noncontiguous ranges [[0,0],[2,3]] plus the X filter yield two points, with native save/reopen and Undo/Redo. The previously built B0 native reader independently confirms exact ordered [0,0,0]/[0,2,0] positions and red/yellow RGB, retained source filters and cleared copied filters. No raw-token calibration is used in this qualification.

This closes the reproduced engine public-token mismatch on 33FC5134. The independent source review covers its UI callers, while actual rebuilt UI execution remains primary/UI-agent-owned. Unchanged full suites and the unfinished feature backlog are not implied by this focused closure. Logs, scripts, native fixtures and reader hash remain private under `independent-review-0541/canonical-33FC5134`.


### Three FR015 reusable-option omissions — independent source approval, runtime pending

Reviewer approved the narrow assembly Constrain/Joint, Surface Trim and plastic Snap Fit memory additions. Assembly persistence uses an explicit allowlist of closed enum choices, switches and detached physical mm/degree values, with bounded joint type and DOF-shaped limits. It omits picked bodies/faces, occurrence IDs, part pairs, editing state, sides, alignment targets, hover/search and saved-reference caches. Existing helpers rebuild fresh input rows for restored center/between-faces modes. Trim retains its face-normal projection switch without retaining the picked direction; Snap Fit retains the bounded 0–3 Catch Direction choice.

The existing-area source tests exercise a real successful OK commit followed by preference JSON reload into fresh geometry in an inch document, checking that source expressions become physical literals and references remain empty. Additional assertions cover rebuilt center/between-faces rows, malformed enum/index/array rejection and disabling option memory. This is approval of source and test assertions; the later compiled UI runtime is not claimed tested here. A separate text-tool Apply proposal is outside this approval.


### Canonical rebuilt UI — actual native-queue lasso/Delete PASS

Reviewer compiled a small external harness against the coherent canonical release's actual UI and engine libraries. It constructs four disjoint synthetic facets, deliberately sets the local raw counter to 1,000,000,000, then uses the native `ui.drag` queue to draw a closed lasso. Actual `dialogs::apply_commands` emits exactly source range [[0,0]] and the distinct public revision token, rather than the raw counter. Native queued Delete changes four facets to three, and Undo restores four. The test passes without GUI control, active-port access, Cargo or copied implementation algorithms. Actual linked-library, source and executable hashes plus logs are recorded in the private `canonical-33FC5134` directory. This supplies actual rebuilt UI execution for the reproduced serialization/delete path, alongside the six-command public CLI checks.

Reviewer also approved the separate graphics test-isolation refactor against exact v0.54.1 source: the default configuration, backend policy, adapter configuration and device callback remain the same, and the production wrapper still reads the same environment and saved graphics adapter. The startup module is unchanged from upstream. Explicit no-adapter test inputs remove dependence on the user's saved GPU selection while retaining backend/flags/power/presentation/latency assertions; new actual adapter-choice tests preserve environment precedence and saved RTX 3090 fallback. That review does not claim those later compiled tests ran or selected a physical GPU.


### Text Apply repeat/checkpoint cohort — independent source approval, runtime pending

Reviewer approved the narrow Text-specific lifecycle extension. Successful Apply precedes rearming: the old preview checkpoint is forgotten without restoration, and a fresh native text source becomes the next editing baseline. Its initialized attempted-parameter record prevents passive preview replay. Later edits establish their own folded Undo step; failed Apply retains the previous checkpoint and Cancel baseline. UID and active-sketch checks protect preview, serialization, apply and repeat placement. Stale Cancel cannot restore its old preview over another active sketch.

For newly created text, Apply enters an ephemeral placement-ready state with no source/path/parameter references and no additional geometry. Only a deliberate eligible primary click in the owning sketch's viewport uses existing sketch-point projection and the native text command under a new checkpoint. Ready-state OK closes and Apply has no geometry/history effect. Existing-text path inputs survive Apply; generic feature input clearing is skipped only for Text. Seven added actual-Harness source regressions cover successive Undo boundaries, post-Apply Cancel, absence of placeholder duplicates, native second placement, failed Apply, foreign/sketch-changed ownership and stationary middle-click Apply versus middle-drag orbit. Source approval is not a claim that the future compiled Text tests or foreground interactions already passed.


### Real Doorbell lasso diagnostic — source math and canonical UI agree; live-window symptom still under investigation

For the primary agent's reported live-window zero-selection symptom, reviewer loaded the authorized private 900,255-facet Doorbell copy into the actual coherent canonical release UI Harness. Using the reported camera, DPR 1.25, logical window 3072 by 1689, Replace mode and the exact native queued closed ROI (1680,832)–(1800,920), the UI selects **10,492 facets in 183 intervals**. Independent production `Session::lasso_scan_facets` with the same projection and polygon returns exactly the same selection. The projected hover point closely matches the live-window report. The harness viewport is [0,34,3072,1655]; actual source/library fingerprints and detailed state logs are private under `doorbell-lasso-D6CF`. No source or original document changed.

This proves that polygon/source math is not empty in the reproduced canonical UI case. It does not explain or dismiss the earlier live D6CF zero-selection result: the primary agent is still comparing live event delivery, state and timing, so that symptom remains unqualified pending its own reproduction or resolution.

### Expanded safe-option memory cohort — source review with one caught compile blocker corrected

Reviewer audited the expanded compound feature allowlists, typed shaft-spline fields, portable scan frame choices, Weld completion boundaries and direct constructor recalls. A concrete duplicate `remember_confirmation` symbol was found and sent back before build; the specialized helper was renamed and all Weld callers updated. Cancel now delegates to the existing confirmation-only recorder, preserving the last successful reusable settings, while successful completion saves the allowlisted options. Fresh names, paths, picks and preview caches remain outside these new records. Source tests distinguish completion-serializer/Cancel coverage from actual successful Dome and Weld operations, without pretending every compound feature ran. This source approval awaits compiled runtime tests. A separately identified pre-existing Move named-CSYS preference issue remains outside this approval until addressed.


The separately flagged Move global-CSYS issue is now source-reviewed and approved: `handle_reference` and `target_frame` were removed from the reusable-extra whitelist used by both capture and restore. Thus old preference records cannot reintroduce another document's named CSYS or component frame. The added regression asserts capture omission, hostile legacy-record rejection and fresh empty reference inputs. Live same-popup reference selection and native Move command/history references were not changed. Compiled runtime remains pending with the frozen UI cohort.


### Native runner input-loss cause — independent source approval of narrow correction

The core agent identified a concrete native/Harness difference: the own-window runner invoked the application's destructive raw-input hook during a logic-only wake, then passed the result to egui `run_logic`, which copies viewport/focus metadata but does not consume or retain input events. Thus control wakes could discard synthetic pointer samples and native device metadata before painting. Reviewer independently confirmed this call path and approved removing that hook only from logic-only passes. Actual painted passes keep the existing hook and focus/device cleanup unchanged; logic-only passes still execute application/control logic and request repaint. No partial input buffering was introduced.

The regression uses the actual extracted production logic helper, with three command wakes before each event of a closed stroke. Assertions preserve queued samples/hook counts, native sample delivery once, focus metadata, repaint requests, all 18 command executions, exact painted event order and final release state. These are source/test-assertion findings. The live-window symptom remains open until the rebuilt native runner passes real four-facet/Doorbell lasso and text/key/Apply checks; a passing Harness alone is insufficient.


### Broad-runtime triage: linked scan reader fixed; two STEP differences proven pristine; carried G2 branch unresolved

The retained IO linked-scan regression exposed real data loss: the new current-format streaming `ImportWire` did not include the already-declared custom `Import.meshes` field, and conversion hardcoded an empty vector. Reviewer patched only that wire reader to deserialize its defaulted typed mesh vector and retain it. Core independently approved the patch. Existing exact JSON/native/cached-native texture/material/geometry assertions remain unchanged. This repairs reading an existing field covered by the custom linked-scan format contract, so it does not introduce another format version. Compiled IO retesting remains required.

Reviewer compiled the exact unchanged STEP integration-test source against the pristine v0.54.1 baseline libraries without changing assertions or digest tables. It fails with exactly the same two byte differences as the updated suite: `stepped_tapered_hole.step` yields bc119beabe613ca9 versus 580fd86750a6eb21, and `thread_crest_band.step` yields 30923bc03bcfd757 versus 2dfb86551d60a9f3. This is direct baseline evidence, not a blessed golden or added known-failure entry. The preceding live roundtrip checks reported no failure in that run. Detailed baseline/current library hashes and unchanged test source provenance are private under `runtime-triage-io-kernel`.

The carried-on G2 failure is not waived. Public G2 r5 on the same boss/rounded-plate fixture succeeds with identical volume and topology against pristine and updated libraries, but the failing unit explicitly forces a private carried-on branch. No pristine kernel unit executable is available, and the bounded public test does not exercise that private route; its root cause remains unresolved pending the appropriate baseline/runtime check.

Reviewer also source-approved the core agent's 3D repair: planar and wire constraint deletion are disjoint again; collapse checks compare against the true pre-drag sketch; final solving holds the native accepted projected goal while retaining constraint checks. An unchanged validated low-level target returns without mutation/solving, with duplicate ignored targets preserving the existing first-target-wins contract. Original ten frame regressions retain their assertions and require coherent runtime rerun.


### Eight UI test migrations and scan captions — source approval, runtime pending

Reviewer approved the test migrations against the intended new behavior, without removing meaningful acceptance. The away-circle marker positive remains paired with the stronger arrow-overlap regression. Scoped component capture checks the selected child, unrelated pending parent and retained native expression before parameter-driven rebuild; inch input checks the exact 31.3563 mm placement and native-history Undo. Shared footer checks require OK/Apply/Cancel and keep invalid OK disabled. Constraint refusal waits for the actual shared dialog/preview error, preserves picks and typed invalid value, then corrects to 5 mm and successfully applies with the same references. Selected CAD export tests now contain two bodies and verify exact Housing-only parameters plus actual STEP/XT reimport of one 960 mm³ body.

The 15 scan-selection captions have matching nonempty keys in all eight locale blocks, with genuine localized terms and no format placeholders. This cohort makes no production Rust behavior change. Source approval does not substitute for the primary agent's coherent compiled test run.


### Doorbell fractional viewport count — independent reference agrees exactly

After the primary agent's rebuilt native runner successfully captured the lasso, its 10,561-facet result differed from the integer-height reference above. Reviewer replayed the exact measured logical window height **1689.59375** (viewport [0,34,3072,1655.59375]) with the same camera, DPR and closed ROI. The actual Harness and independent production Session selection now both return **10,561 facets in 186 intervals**, with full interval-for-interval equality asserted. The earlier integer height 1689 returns 10,492; no expected count was relaxed.

The rebuild had replaced the release UI/engine libraries, so at the primary agent's authorization this comparison uses the coherent prior-CI libraries solely for unchanged projection/lasso reference math. It does not qualify the new native runner by itself. Source, executable/library hashes and exact state logs are private under `doorbell-lasso-D6CF/fractional-ci-*`. This confirms the measured viewport extent accounts for the benchmark selection-count difference.


### Corrected linked-scan reader — unchanged original three-format regression PASS

Reviewer executed the original `linked_scan_imports_keep_embedded_textures_in_json_and_containers` test and its original fixture helpers against the corrected release libraries. Only external crate-path bindings changed; assertions and fixture values did not. Both mesh-only and mixed CAD/scan cases pass JSON, native container and cached-native container roundtrips, exact document equality, successful model evaluation with one/two bodies, exact authored appearance/material/image bytes, required appearance-blob metadata and protection against native cache overwriting scan attributes. This closes the identified streaming-reader loss on that corrected cohort. IO SHA-256 is 47E611712D2F3C131AC6B8049123D71C7CC0F1A8ED5D54FE26238C160D174F31; Doc SHA-256 is 56F4A3E9F8D48F13306A8A083CA75DE59CCEADA7ABEEBD12BC6B845AD6787FFC. Complete library/helper/harness fingerprints and logs are private under `corrected-linked-scan`.

### Completed broad-run census — failures remain visible

Independent parsing of the complete broad log finds **52 unique FAIL cases plus three separate ABORT cases**. The earlier 40-case census was incomplete. Seventeen FAIL cases carry the prior baseline classification; this review does not newly waive them. One additional STEP failure has direct pristine-baseline proof above, while the private forced G2 branch remains unresolved. The corrected linked-scan case now passes; ten 3D cases, eight UI contract migrations and the ambient graphics fixture have approved source corrections but still need coherent runtime reruns. Thirteen additional UI/catalog cases remain owner-triaged, including a real glass-sort/LOD eligibility conflation and missing 3D-dimension command-search entry. The three stack-overflow aborts remain separately visible. Machine-readable per-case classification and extracted details are private under `final-broad-*`; no golden expectations or known-failure rows were changed.


### Native 033AC45B foreground evidence — bounded input and repeat cleanup checks

Reviewer inspected the primary agent's private native Text result: existing-text Apply followed by pending-edit Cancel and Undo passes; stationary middle-click Apply has the same successful boundary behavior; OK commits and closes. This is primary-agent foreground evidence on the DX12 RTX 3090, not a reviewer-driven GUI test or qualification of a later artifact.

The native Doorbell benchmark contains ten delete and ten isolate repetitions on the same 900,255-facet copy, each selecting exactly 10,561 facets. Delete yields 889,694 and Undo restores 900,255; isolate retains exactly 10,561 and Undo restores 900,255. Every result reports zero degenerate facets, nonmanifold edges and winding conflicts. Confirmation-to-changed-model/LOD/native-screenshot medians are **1.336 s delete** (range 1.125–1.735) and **0.3515 s isolate** (0.328–0.484). Corresponding Undo medians are 1.539 s and 0.860 s. These include polling/PNG return and concurrent compilation/test load, exclude drawing the selection, and are not direct GPU presentation timestamps. The repeated-delete subsecond target remains unmet.

### Additional UI tail corrections — independent source approval

The real glass regression now separates scan LOD eligibility from the old size/repeated-use eligibility for non-OIT instancing. Small single Glass/Faded meshes again return to CPU triangle sorting; OIT and large/repeated paths retain their prior behavior, and authored/hidden meshes retain LOD protection. Command search now includes the already-handled 3D dimension editor. Test migrations preserve the added source-edge input and explicit matching defaults, remembered section bounds, sticky shared-header geometry/scroll/Cancel checks and explicit OK after repeat Apply with exact feature/Undo counts. Coherent compiled runtime remains required.

The primary agent reports all three earlier stack-overflow aborts pass individually with the repository's specified 8 MB `RUST_MIN_STACK`, using the exact same test executable. This is a test-runner environment diagnosis requiring its saved logs; it does not establish physical SpaceMouse hardware testing or a source fix.


### Strict programmatic 3D moves versus projected cursor drags — source contract correction

Focused runtime found the first generalized accepted-goal change made strict `sketch.move3d` requests project onto constraints, violating an existing exact-target regression. This was not fixed by weakening that test. The follow-up source introduces explicit optional boolean `project`, default false: programmatic to/by requests preserve exact-target refusal and existing to-over-by precedence; only the native cursor `sketch3d::drag_to` caller opts in to manifold projection. The boolean is typed in the schema and validated before any wire/lift mutation, including with relaxed parameter checking. Null and nonboolean inputs refuse atomically. Existing shrink/constraint checks remain.

Reviewer approved the final engine/schema/UI source and the expanded test: absent/false/malformed flags preserve document/history on impossible targets, while true retains the 13 mm dimension and fixed anchor during a real projected move. The original strict regression remains unchanged. Both routes require the next coherent runtime rerun; the earlier nine-of-ten focused result is not a full pass.


## Current independent qualification verdict (successor builds still running)

**Bounded passes establish preserved workflows; they do not establish that every feature request is complete.** The successor coherent UI/engine tests and desktop build are still running, so earlier immutable artifact hashes identify historical evidence rather than a blanket qualification of that future executable.

| Area | Current evidence and remaining gate |
| --- | --- |
| Canonical scan-selection tokens | Six public CLI routes, atomic refusals, saved/refitted recipes and actual native-queue four-facet UI deletion passed the canonical cohort. |
| Linked scan appearance persistence | Real streaming-reader loss fixed and the unchanged original mesh-only/mixed three-format regression passes corrected release libraries. |
| Native event delivery | Narrow own-runner fix source-approved; actual runner unit log passes 18/18, and primary-agent native four-facet/Doorbell/Text evidence now captures previously lost input. Successor artifact still needs final matching checks. |
| Real textured BMW | Independent read-only exact material/JPEG/UV integrity passes on actual foreground remesh/decimate outputs. No universal texture-distortion, edge-preservation or fitting-deviation guarantee. |
| Selected CAD exchange | PSU STEP/XT reimport as one closed two-shell body with expected volume/bounds; XT repair/metadata warnings retained. Assembly hierarchy and separate NX-part acceptance remain unqualified. |
| 3D movement and constraints | Source fixes preserve deletion, collapse checks, strict numeric targets and explicit cursor projection. New true cursor test checks 13 mm/fixed anchor/one Undo. Original coherent tests and final cursor replay are required. |
| Safe reusable feature options / Text Apply | Allowlisted options, fresh references and checkpoint boundaries independently reviewed; successor unit cohort remains required. |
| Performance | Ten real Doorbell delete/isolate repetitions have exact counts and clean topology. Isolate median is 0.3515 s; delete median 1.336 s, so the subsecond repeated-delete goal remains unmet. |
| Broad checks | Complete older broad-run census is 52 FAIL plus three ABORT. Three aborts pass on the same executable with repository CI stack size. Fixes and baseline proofs are tracked per case; final coherent retest remains required. |
| Native NX and unfinished requests | Native NX `.prt` writing, complete assembly interchange, associative reconstruction/moves, automatic automotive patch networks and other explicit backlog limits remain incomplete; code presence is not acceptance. |

No test assertion or golden was weakened to dismiss the public-token, linked-scan, native-event or strict-move failures. Each has a concrete reproduction, scoped correction and explicit runtime gate. User documents/scans remain outside Git; private checks use authorized copies. The primary agent reports one native window with eight documents retained, including the protected 34-body fitting jig. Reviewer did not control the user's GUI for these independent checks.


### Live 1E5EEADD / D6B24647 cohort — new bounded foreground checks inspected

The primary agent reports the new single native window uses desktop SHA-256 `1E5EEADD24067458D2C8B7BB7D5C5BDF0EFFFA89F222C339C1A4B9A84C11114E` with matching CLI `D6B246471A2D2F2FE626C34AFA01E2E73EBDC57C943C164108DA0DF11CBF9DAD`. Reviewer read the new private foreground JSON evidence. Both body and component manipulator cases align the chosen handle axis with the reference normal (cross product zero, positive dot one), apply 7 mm along world Z, keep the popup open and preserve the applied result on Cancel. One Undo restores the original box; its 1,000 mm³ volume remains unchanged.

The real native 3D cursor check now distinguishes the exact-target API from interactive projection: the impossible strict numeric move refuses without mutation; cursor dragging reaches [12.658891736378148,2.9584556793666703,0] while the start remains [0,0,0] and length is 13.000000000004611 mm. Reported freedom is two DOF with a fixed start and tangent-plane directions at the movable end. One Undo restores the original wires and constraints. This is inspected primary-agent foreground evidence, not a reviewer-driven GUI operation or a universal solver qualification.

Fresh matching-CLI MCP initialization reports version 0.54.1, 35 tools, endpoint 127.0.0.1:27878 and the same active 34-body Full-fitting-jig. Eight documents and one window are reported retained. The configured aliases target the new endpoint, but an already-running secondary client still holds its older server connection and needs its normal next refresh; no claim is made that every live client has reloaded. The recorded wasm check successfully compiles 41 crates (with warnings); it is not Android device qualification.

Final coherent native unit compilation is undergoing a serial retry after artifact/metadata mismatches, and the array-size test lint correction is being rerun. Those checks remain pending independently of the valid bounded foreground evidence above. Native NX writing, the private carried-on G2 case, baseline limitations and unfinished requests retain their existing status.


### Forced private G2 case — now proven identical on pristine v0.54.1

The earlier unresolved classification is superseded by an actual pristine kernel unit build and run. Reviewer independently confirmed the pristine checkout is clean at c8cf30aafdb524964e11f46a48bc2ccd4009da0f, and its `blend.rs` bytes exactly match the migrated source (SHA-256 924b074bf7f527d47b6b8a72f877099d1afd1e726ac398eeddc9130d9d5313cf). The pristine unit executable SHA-256 is B361344CA531E691420CD329A3323F3FA58069A5FE868077819F5D63F5C3C1C9. It fails the exact private forced G2 r5 test at line 2852:126 with the same complete error as the migrated broad run: joining added material deletes face 9 and merges the solid into the outside. Reviewer compared the entire failure string for exact equality, not only a similar symptom.

This establishes a pristine baseline/platform limitation rather than an upgrade-introduced regression. The geometry failure is still real and is not fixed, blessed or hidden; no golden or known-failure row changed. Census classification now reflects this evidence. Source/executable/log hashes, Cargo dependency fingerprint and baseline dependency artifact hashes are private in `runtime-triage-io-kernel/pristine-private-g2-proof.json`.

The corrected full-workspace clippy log also completes successfully in 3m23s. Reviewer directly viewed the new-pair native BMW screenshot: photographic blue badge, red license-plate area and green floor texture are visible on the loaded scan. This is visual rendering evidence on that saved scene, not a new remesh operation or universal texture-quality proof.


### Latest D6B24647 CLI — independent live-artifact exchange rerun PASS

Reviewer directly executed the immutable projection-tail CLI (full D6B24647 SHA-256 above) in isolated explicitly headless MCP subprocesses, without connecting to the user's window. Existing selected PSU STEP and XT outputs each reopen as one closed body, two shells, millimetre units, expected 21,769.3545537503 mm³ volume within 1e-7 and bounds within 1e-10 mm. XT's repair and metadata warnings remain recorded. Both private input files retain their original hashes.

The authorized TV SPACER `.prt` copy also imports through the current independent reader: one closed body, one shell, eight faces, fourteen edges, eight vertices, 17-by-17-by-16 mm bounds, volume 3161.22760767473 mm³ and area 1511.190612712665 mm². Public native save/reopen preserves those measurements, topology and units within the original 1e-8 checks. Its source-copy hash remains unchanged. These three concrete inputs pass on the latest CLI; this does not establish general NX-reader coverage or native NX writing. Detailed RPC logs, expected-hash checks, scripts and measurements remain private under `latest-D6B24647-exchange`.


### Fresh application graphics unit and corrected UI fixture review (2026-12-03)

Independent execution of the fresh Cargo test-bin `solidcraft-7b4ebfc5e2a42327.exe` (mtime 10:09:57; SHA-256 `3DF901143C7C2E73910FDA57839B4C6306F7FCE7E351256C3E23A6E2EB98AEEB`, unchanged before/after) passed seven exact `msaa_tests` with the repository CI 8 MiB stack. The test list and Cargo test-bin fingerprint identify the new named-adapter precedence test. Actual passing cases cover environment/saved adapter precedence, default wgpu setup, scene default/explicit MSAA, depth-format sample choices, backend policy, software adapter and software sampling. Private logs/fingerprint/results are in `independent-review-0541/current-app-graphics-unit`. This closes the ambient-settings fixture runtime gap; it is not another physical GPU rendering test. No Cargo, GUI, settings or user documents were touched.

Independent source review approved the ten UI test-only fixture corrections after the fresh focused unit exposed setup errors. The corrected tests retain the pending-parent prerequisite and scoped expression/rebuild checks; real UI CAD reopen and selected-only 960 mm³ output; actual preference string/load protocol and reference exclusion; repaint before resolving a resized Dogbone footer; real native cloud source and all six canonical-token serializers; explicit 3D mode and fixed-origin/13 mm/one-Undo cursor acceptance; saved stale Text callback ownership across legitimate context transitions; and repeat Text placement at the unchanged world coordinate with explicit canvas-versus-popup hit assertions after moving the popup. No production change or weakened geometry/Undo/refusal assertion was found. These corrected test sources still require the next coherent UI unit execution; this is source approval only.


### Experimental native-part probe: internal pass, external checksum failure

An isolated fresh `D6B24647…` CLI opened the exact authored 1652-byte probe (`5DB4637B8779C5ED8032E03D91F34F88AA46B25F21C6077118DA18393B3B444F`) as a closed analytic cube: one body/one shell, 8 vertices/12 edges/6 faces, 1000 mm³ volume, 600 mm² area, centroid [5,5,5], 0–10 mm bounds. All source-dialect/topology/passthrough warnings remain. Independent execution of the inspected authored encoder reproduced the exact file bytes; only the cube geometry and one authored label attribute are present, without arrangements or a private CAD/template input. The native export API still refuses missing root/current-body/native-units/header contracts. Evidence is private `nx-authored-probe-D6B24647`.

These internal checks do **not** establish NX compatibility. The user subsequently manually tried this exact probe in NX and reported the screenshot error **“Checksum of data read does not match stored Checksum”** (reported to this reviewer by root). External acceptance for this file is therefore **FAILED**, not pending or passed. No reviewer NX automation or production export-guard relaxation occurred; the exact file remains a negative fixture for checksum work.

During the coherent broad run, `linked_source::tests::insert_designs_panel_asks_how_a_picked_design_comes_in` exposed an eleventh test setup assumption: it expected a fresh unchecked mode immediately after completing Keep+Flexible, despite the requested persistent feature options. Independent source review approved the test-only correction: assert the restored true/true options, click the actual Keep checkbox off and repaint, assert both false, then preserve the original flat linked-component count and paste-preference assertions. Cancel, disabled Flexible, and flexible structured-link acceptance remain. Corrected runtime is pending; no production change or baseline waiver was made.


### Complete coherent broad-run census and remembered Extend defect

The complete serial run in `update-final-coherent-serial-retry.log` finished in 3993.707 s: **27,274 run; 27,243 passed; 31 failed; 105 skipped; zero aborts** (19 slow). Independent parsing deduplicated repeated final failure lines by exact binary/test key. The private atomic `current-coherent-census.json` records all original failure lines and full-log SHA-256 `35903B19E9E1C5F60C5F28C86DA1D354DAE01D3EEDE5F047DCD11AE04ABE74AB`. The 31 failures classify as 19 previously registered or independently pristine-proven baseline/platform cases, 11 identified old UI fixture assumptions with reviewed corrections, and **one genuine new production defect**. No additional unexpected failure or abort was found; no Known/golden entry was changed. This is not a green-suite claim: corrected fixture execution and the production fix require fresh coherent tests.

The new defect is remembered Surface Extend “To Object”: generic preset restoration created an Extrude-style target mask (faces/vertices/snap points), making the remembered Extend target reject planes and bodies. The original broad regression reached its actual body-target acceptance assertion and failed. Independent source review approved the narrow fix: Surf::Extend restores its original planes/faces/bodies mask and typed mode, repairs any existing target input, and clears old references; other features keep their native mask. The strengthened original test checks active empty restored target, all three permitted kinds, excluded Extrude point kinds, actual `Dialog.pick` of the body, exact 30 mm geometry and reopened body reference; earlier face/distance/plane/Undo checks remain. Runtime qualification is still pending the subsequent unit cohort.

### Probe 02 remains externally rejected

Independent review reproduced the exact private probe 02 (`B6D0CE91B151A3FD5874623481A53A8B3A973224FE17F0F962B6D86AD8C74E25`): the only changed byte versus probe 01 is offset 9, changing the authored header offset from 0 to 112. Direct read-only inspection of six authorized reference copies confirmed their header word at offset 9 equals the UG_PART directory payload offset, with all copy hashes unchanged. The checksum tail remains zero and the algorithm/coverage remain unknown. A fresh immutable CLI internally measured the same exact analytic cube, retaining the source-dialect warning and unresolved production export guard. These checks establish a bounded offset relation, not a checksum contract.

The user manually tried probe 02 and again reported **“Checksum of data read does not match stored Checksum”**. Root subsequently performed the explicitly user-requested NX MCP bridge check on that hash: NX v2412 returned `NX_VERIFICATION_FAILED` for `work_part`, with `mutation_outcome: unknown`; the recorded after-status had zero loaded parts. This reviewer read `nx-probe02-bridge-verification.json` but did not operate NX. The bridge error itself does not report the checksum text; that detail comes from the separate user screenshot. Both exact probes remain external failures and negative evidence. No additional manual trial is justified as a checksum fix without demonstrating the container/integrity contract.


### Independent 51-case unit rerun and latest production fix checks

The fresh default CI UI unit `solidcraft_ui_egui-607f335e122771ee.exe` (mtime 12:09:54, SHA-256 `4F763356CEA063B20F6B1D915A87AD3897AB3737C4D8785AE50F6D22A08DAAEF`) passed **50/51** exact focused cases, zero aborts, with the executable hash checked before and after each case. Cargo test-lib and dependency fingerprints are captured in private `prelatest-default-ui-51/results.json`. This unit began compiling before the later Extend and notification fixes, so those cases were deliberately excluded. All 11 earlier fixture corrections were included; the sole remaining failure reached a new exact formatting assertion: remembered 30-degree angle serialized as `29.999999999999996 deg` instead of the test's exact `30 deg`. This is still an open test failure pending units-aware physical-value analysis and coherent rerun; it has not been waived. The other cases, including actual selected STEP/Parasolid reimport, Text placement and independent Undo boundaries, six canonical token serializers, nested scoped capture and native 13 mm cursor projection, passed.

Independent re-execution of five exact existing `messages.rs` test bodies against the actual E46 production UI library passed **5/5**. Each extracted body was compared exactly to the source; library/source/test hashes and the unique desktop application Cargo fingerprint's matching UI dependency were independently checked. This covers eviction/interleaved repeats/more than 200 active events/explicit dismissal and long-text normalization on actual production methods, not a full Cargo unit or another foreground operation. Evidence: private `notification-E46-independent`. The latest full 55-case unit gate remains pending the coherent new artifact.

Root's actual E46 foreground Extend evidence was independently read: remembered target was active and empty, actual browser body selection was accepted, OK produced Sheet bounds x=5..30 mm and area 250 mm², and one Undo restored x=5..20 mm and 150 mm². The source feature preferences were restored and the scratch closed. This closes the real remembered-body target route on that application artifact; the broader face/plane and complete UI unit cohort still require their recorded gates.

### Current assembly exchange: NX bridge acceptance failed or not started

The isolated D6B CLI exported the authorized Doorbell assembly (13 measured bodies) into exact private XT and STEP files, with the original source SHA unchanged. Independent checks verified the output hashes against `current-assembly-nx-exchange/results.json`. Root's recorded NX bridge attempt did not establish interoperability. XT assembly mode was rejected before starting because that bridge only preserves structure for STEP; XT geometry mode was also rejected by bridge header prevalidation before any Parasolid translator. These are not evidence that NX's translator rejected the transmit stream. The STEP attempt selected `Step214Importer` for AP242 and NX explicitly returned code 3520150 requiring STEP242, followed by `NX_ROLLBACK_FAILED` with partial mutation status. Further mutations stopped. Recorded status and part listing afterwards showed zero loaded/work/display parts, and view capture returned `NX_NO_WORK_PART`. No assembly structure or separate NX part acceptance is claimed. This reviewer inspected the raw reports and did not operate NX or bypass bridge checks.


### Standalone XT envelope and minimal-body external failure

Independent visual review of the primary Siemens format-reference pages and seven private synthetic tests approved only a bounded common-header experiment. The wrapper preserves the actual V13 schema and complete original T-stream bytes; it never relabels them V12. The primary document's independent-writer V12 restriction remains an explicit limitation, so envelope framing is not full body-grammar compliance. A root-operated isolated assembly candidate reached `ParasolidImporter` but failed with modeler code 820900 and partial rollback status; this was not interoperability success.

To separate assembly structure from single-body exchange, an explicitly selected, newly authored 10 mm cube was exported by the immutable D6B CLI. Independent pretest checks confirmed its exact private candidate SHA `7C3D864C32D073B09D6AE2AA694E565F53301BD9C29932A5D3246CAADD5E26FB`: a 348-byte reviewed header plus the byte-identical 13,050-byte raw export. Source, raw and wrapped internal readers reported one closed cube, one shell, six faces/twelve edges/eight vertices, 1000 mm³, 600 mm² and 0–10 mm bounds. These are internal results, not Siemens kernel acceptance.

Root's subsequent authorized isolated NX test of that exact cube **failed** through `ParasolidImporter`: `NX_IMPORT_FAILED`, NX code **820533**, **“Archived part has different size settings”**, wrapped by `NX_ROLLBACK_FAILED` partial status. The reviewer independently read the adjacent raw `nx-bridge-result.json`; further imports stopped and recorded status showed zero work/display/loaded parts, with capture returning `NX_NO_WORK_PART`. This is a demonstrated external single-body writer failure, independent of assembly complexity. The standalone Parasolid writer is therefore **not qualified for NX exchange**, despite internal reader roundtrips. No production fix, guessed unit/schema/header value or new probe is justified by the internal passes alone.


### Final coherent focused UI gate: 55/55 passed

After the earlier 50/51 run exposed an overly exact angle-text assertion, independent source review approved the test-only physical-angle check: explicit portable degree units, real expression evaluation rejecting parameter lookups, and radians within 1e-12 of the independently expected PI/6. No production rounding changed and all OK/prefs/mm/reference/refusal assertions remained.

The fresh coherent test-lib executable `solidcraft_ui_egui-804ed8d39e24c4a5.exe` (mtime 12:52:48, SHA-256 **`DDEF29E7D9F092F243CCE6560D9DCA2B26F36DE8DD8F13690218133D1A5057DF`**) then passed **55 exact actual unit tests, zero failures/aborts/ignored cases**. Its Cargo test-lib fingerprint SHA is `7395E095DB4DAD72FF517ECECDC752C6899E0A50C0C080F45A21231A2ECE0CA3`; matching dependency fingerprints/artifact hashes were captured. Frozen Extend/notification source hashes and the final angle-test source SHA `845E0FE7B7A81EE42BE74F01DA14BE8F58C9A5E703E633D0C3A504F38AA1C002` were verified before execution. The UI compiler began after that test-only correction. The executable hash was checked before and after every test and at completion.

All twelve previous failed cases are included: eleven source-reviewed fixture corrections and the actual remembered Surface Extend acceptance-mask bug. Additional tests cover the automatic marker/triad priority for bodies/components, scoped native expression capture and inch offsets, actual selected STEP/XT output reopening, safe physical option memory without stale references, Text Apply/Cancel/repeat placement/MMB orbit and independent Undo, fixed-origin native 13 mm cursor projection, delayed tangency and idle preselection, all six canonical token serializers, remesh/report retention and honest profile errors, glass fallback, UI translations/search, and persistent notifications including more than 200 active events. Private per-case logs and provenance are in `independent-review-0541/extend-corrected-unit-final/results.json`.

This closes the focused failure→fix→actual-unit loop for that coherent UI cohort. It does not rerun all 27,274 cases after those narrow fixes, turn baseline platform failures green, demonstrate physical SpaceMouse hardware, complete the feature backlog, or qualify NX/Parasolid interoperability.


### Precision discriminator 03: external failure remains

The private selected-cube discriminator `29D5AC802C291CE78871369B3756B09D5046D7F56231F4A77CA79CFBBF72A868` changed exactly one proven `BODY.res_linear` token from 2e-8 to the primary document's stated normal value 1e-8. Independent pretest review verified the exact V13 field mapping, byte span, unchanged size=1000/schema/header and all remaining bytes. “Normally” was never treated as proof of the NX setting or a production fix.

The reviewer independently read the actual adjacent NX bridge result: `ParasolidImporter` returned `NX_IMPORT_FAILED`, NX code **4625015**, **“The Parasolid file is corrupt.”**, nested in partial `NX_ROLLBACK_FAILED`. Before and after records showed no work/display/loaded parts and healthy idle status; capture returned `NX_NO_WORK_PART`. The changed error is not evidence of a valid file. No producer patch or further probe follows from that result. Public-schema structural audit may continue read-only; the focused 55/55 product-source qualification is unchanged and does not imply writer interoperability.


Independent follow-up source audit did not establish another concrete public-contract violation in the minimal cube. The writer's root node 74 is a parts-array root, so a partition WORLD cannot simply be assumed missing. BODY construction/boundary heads are distinct; geometry-owner rings and the embedded 2D-curve exception, loop/fin/vertex chains, and the tolerant-edge null curve representation appear consistent with the reviewed public definitions. This source-level consistency is not native validation. V12-era unused fields and differences between its tables/C structures do not justify guessing a V13 field value, deleting a field or relabeling the schema. A responsible next step requires authoritative semantics for the declared dialect, a native entity/invariant diagnostic, or a genuinely implemented and independently reviewed V12 writer. No further probe is recommended from the generic corruption error alone.


### New full-CI finding: GLB/JSON alias hostile-parameter panic

The full-CI `hostile_params_never_panic` run exposed an actual added-code regression: `file.export_glb` and `file.export_json` cloned arbitrary JSON then assigned `params["format"]`, which panicked for scalar/array inputs. This is not a baseline waiver. Independent review confirmed the failure log and the precise two wrapper paths.

The narrow staged fix validates that parameters are an object before cloning its map, inserts the forced alias format, then delegates to the unchanged normal export implementation. Null/scalar/array inputs return structured BadParams; empty objects and `path:null` still receive ordinary missing/invalid-path refusal. The caller value and valid alias-format override remain unchanged. Two added existing-area regressions cover both aliases and ten hostile shapes each using catch_unwind, nonempty Undo/Redo/pending expression and selection state, exact document identity/content/revision/history checks, and no output writes; successful cases validate real GLB magic/version/length and native JSON design readback despite conflicting supplied format. Independent source review approved this focused patch without edits. The rebuilt production engine passed both regression cases, including 20 invalid requests. The paired release CLI independently rejected malformed requests and produced a verified GLB and a readable design JSON on valid input. The prior 55/55 UI cohort is retained as bounded earlier evidence, not silently extended to a later engine build.

## Completed test inventory after the desktop restart

The first run recorded 23,992 test outcomes. The continuation selected the remaining 6,633 cases by binary and test name. Across both runs, 30,602 passed, 23 failed and none aborted. The failures comprise 18 registered platform or upstream cases, two additional failures reproduced on pristine upstream, two UI cases that passed on the corrected UI test binary, and the malformed export aliases fixed and retested above. The full hostile-input sweep has yet to run on the final engine.

The NX Parts Library addition has a separate qualification scope. Restoring three driving dimensions on a decoded Block was tested through an edit, save, reopen and second edit. None of the 366 project files inspected supplied the complete records required for that reconstruction.
