# Development fork changelog

This records changes in the `crokatron` development fork relative to upstream SolidCraft. It is not the upstream release history. Upstream authorship, licences and notices remain in place. This fork is not endorsed by Tangency Labs or by the CAD vendors named in compatibility documentation.

The entries below describe experimental implementations in the working source. They are not a promise of production readiness, commercial CAD feature parity or a passed full release qualification. See [feature requests](FEATURE_REQUESTS.md) for outstanding acceptance criteria.

## Unreleased - 2026-12-03 migration in progress

- Added independent import of supported NX assemblies that keep their component parts in the same folder. The reader checks each occurrence's source reference and rigid placement, including repeated uses of one child. A missing child or an ambiguous binding stops the import before a partial assembly is added.
- Right-click an NX Parts Library card and choose **Import options** to open it with explicit settings. **NX assembly placement units** lets you specify mm or inches for translations when a parent omits its units. **NX solid geometry** lets you open a complete stored body when NX feature suppression cannot be reconstructed. The resulting solid can be measured and used as base geometry. Its original editable history and its active configuration remain unverified.

- Corrected the message for bodyless NX parts that list themselves in their reference tables. The importer now reports that it found no solid to transfer when there is no evidence of external component parts. Datum-only and sketch-only reconstruction remains open.
- Added NX `.prt` files to the Parts Library. Double-click opens a part and Insert adds it to the current design. The experimental Block importer maps three named source dimensions when the file supplies their bindings and the rebuilt box matches the saved solid. Tests on decoded feature data cover edits and save/reopen. None of 366 project files inspected qualified for this mapping.
- Added `--accept-file-opens` for an interactive desktop started with `--control`. Subsequent file launches using the same settings profile can open documents in that window.
- Fixed the GLB and JSON export commands crashing on malformed parameters. Regression checks verify the document and its undo history survive the error and valid requests write the requested format.
- Corrected remembered Surface Extend "To Object" targets so planes, faces and bodies retain the feature's selection policy, while old geometry references are cleared. The new actual UI unit and foreground body-pick/geometry/Undo checks pass.
- Protected undismissed file notifications from ordinary history eviction. Repeated active export events coalesce; explicit dismissal and Clear release them. Flood, ordering and dismissal regressions pass on the new actual UI unit and production library.
- Independent focused qualification passes 55/55 on the corrected UI test executable. The broader suite retains separately reported baseline/platform failures and is not declared green.
- Direct NX verification exposed an unresolved Parasolid writer defect: even a minimal cube was rejected. Internal reimport results below do not establish external compatibility. Native `.prt` writing also remains unavailable; no experimental header/precision variant has been installed in the application.

Target: upstream **0.54.1**, merged into the customized fork in a separate worktree. The original 0.40.1 checkout and user documents remain preserved. No updated binary is qualified for delivery yet.

- Adapted custom mesh, textured-scan, move-handle, shortcut, sketch and exchange features to the newer architecture and native spatial solver.
- Added compatibility migration for saved spatial relations onto the upstream solver. Ten original-version fixtures provisionally pass updated-CLI reopen/solve; independent review also verified actual new-loader/native-solver/save/reopen migration. Final executable qualification remains pending.
- Added persistent named facet regions and an asynchronous manager. Hidden areas preserve source facet IDs and authored appearance; render, picking, lasso and undo acceptance is in progress.
- Added exact CAD-to-scan distance measurements, point probes, measured-sample colors, tolerance and coverage reporting. This is not yet a continuous surface deviation map.
- Added section-profile maximum/RMS fit-error reporting and conservative full-circle recognition with line fallback.
- Expanded safe per-feature option memory for new upstream tools; geometry picks remain subject to revalidation.

Earlier native app/CLI compilation passed in 4m06s. The exact-upstream layer gate passed for 52 crates with no violations, and mesh-decisions passed with 121 known sites and no new violations. These are not a full CI or release qualification verdict.

The subsequent geometry relocation passed strict standalone kernel Clippy, a WebAssembly compilation check and **41 focused optimized kernel tests** (30 scan, five patch-matching, six manipulator cases). Independent bounded source tests passed 20/20, and the shared UI-kit suite passed 688/688. Frozen-source safety review approved 18 precise proofs with no new open exceptions. The updated app/CLI build and broader application tests remain in progress; these results do not qualify a distributable binary or complete the feature-request backlog.

Provisional foreground tests on the updated build exported the selected PSU Enclosure while its scan remained visible; STEP and XT each reopened as a closed body with two shells and volume 21769.3545537503 mm³. The BMW scan remeshed from 3,609,748 to 2,492,267 triangles and decimated to 1,246,135. Undo/redo and photographic appearance were exercised. Independent native-copy checks preserved JPEG bytes/material definitions and valid UV cardinality; the observed decimation took 4.73s including control/UI overhead. This is one workflow, not a general performance or surface-interoperability guarantee. An optimized rebuild subsequently passed in 11m08s; later interaction and registry fixes still require the final rebuild and complete test/review gates, which have not yet passed.

Bounded foreground checks on executable **BBDADE** passed idle preselection, Ctrl-removal and Delete with an empty selection, preserving the two-wire sketch; reselected Tangent endpoints reduced spatial freedom from 9 to 4 DOF. Both body and component move checks aligned a handle axis to a face, applied 7 mm while keeping the tool open, preserved the applied move on Cancel and restored the previous placement on Undo. Private `body-move-final.json` and `component-move-final.json` record these placements. This does not establish associative moves or Move Parents.

Three repeated doorbell closed-lasso deletions each reduced 900,255 facets to 879,034, with undo restoring the source. Delete-to-inspected-result observations were **1.415 / 1.169 / 1.217 s**; undo was **0.997 / 0.903 / 0.907 s**. Delete timings include 0.24 s helper dwell and inspection overhead during concurrent compilation. They supersede earlier click-return performance observations; the subsecond repeated-edit target remains unmet. Final release qualification remains pending.

The latest BMW foreground sequence on **BBDADE** again produced **3,609,748 → 2,492,267 → 1,246,135** triangles, with Apply keeping the tools open and Undo/Redo restoring the expected states. Global Remesh took **6.231 s** and Decimate **7.545 s** to the changed model including control overhead; these supersede the earlier 4.73 s decimation observation for this sequence. Independent read-only checks of all three private native saves passed finite geometry, UV cardinality and material-row validity, preserving two exact material definitions and the identical **3,501,806-byte JPEG**. Vertex colors were absent throughout; original source hashes were unchanged. Inspection found zero invalid facets, nonmanifold edges or winding errors; boundary-edge counts changed from 20,072 to 20,113. This is not proof of every triangle's texture distortion, a geometric deviation bound or qualification of the latest registry rebuild.

Android feasibility is researched, with browser-first prototype gates and explicit worker, input, memory, file and MCP limits. No Android package or device support is claimed; see [assessment](docs/android-feasibility.md).

See [migration acceptance](docs/update-0.54.1.md) and the [independent review](docs/update-review-0.54.1.md) for actual test outcomes and open gaps. Native NX writing, associative move/parents and automatic patch networks are not declared implemented by this migration.

## Unreleased — 2026-11-17

Base: upstream SolidCraft 0.40.1, commit `0c529228`. This date groups the current development work; it is not a public binary release date.

### Move bodies and components

- Shared editable handle coordinate system, **Move handles only**, reference CSYS selection and placement alignment.
- Automatic hover targets for vertices, exact edge midpoints, circle centres, cylindrical/conical face-axis centres and true 3D virtual intersections of straight edges.
- Orange inferred markers with dark outlines, retained hover targets and explicit snap modes.
- Axis clicks arm alignment to edge directions or face normals; dragging translates and double-clicking reverses an axis.
- Compact handle origin/orientation dock and editable distance/angle beside the selected manipulator. Manual values remain accessible.
- **OK** confirms and closes; **Apply** confirms and keeps the move tool open; middle-click applies while middle-drag remains navigation.

Alignment records a transform at the current reference pose. Associative geometry alignment and **Move Parents** are not implemented. See [move handles](docs/move-handles.md).

### Shortcuts and input devices

- Import supported user-authored NX `.mtx` accelerator assignments with an explicit mapping, conflict and unsupported-action report.
- Preserve unrelated bindings by default; optionally replace conflicts. Applied bindings persist in preferences.
- Per-device SpaceMouse button mappings, including adding numbered rows, discovering tapped buttons and retaining disabled mappings.

MTX import does not imply support for every NX command or every factory shortcut. Button configuration does not modify vendor-driver profiles. Personal shortcut files and settings are not part of the fork. See [shortcut documentation](docs/nx-shortcuts.md).

### Scan editing and reconstruction — experimental

- Mesh editing workspace with lasso delete/isolate, direct vertex/edge/face operations, region selection, automatic region detection, cleanup, island removal, smoothing and topology inspection.
- Plane trimming controls, scan alignment to planes/datums, landmark alignment and scan mirror-plane tools.
- Texture/colour data carried through supported mesh edits using per-corner UVs, colours and material assignments. Global remeshing and decimation transfer these attributes and retain source image materials; protected boundaries can prevent reaching a requested reduction target.
- Copies of selected scan patches and point clouds, live slices, section sketches and automatic section-profile tools.
- Guided reverse-engineering workspace: preserve and clean, establish datums, inspect regions, create profiles, reconstruct surfaces, then check and deliver. This groups tools; it does not automatically certify completion of each stage.
- Bounded plane, cylinder, cone and freeform surface fitting with retained trim loops and measured sample residuals. The current freeform fitter uses a bicubic height-graph patch, not a general automatic automotive patch network.
- Neighbouring surface-patch matching includes G1/G2 construction and diagnostic reports for supported patch configurations.

Historical 0.40.1 snapshot: CAD-to-scan deviation was not available in its guided workspace. The 0.54.1 migration adds sampled exact measurements as described above; it does not establish a continuous deviation map. Measured fit residuals and continuity diagnostics are not continuous error certificates. Performance targets and broader texture/seam qualification remain open.

### 3D sketching — experimental

- Spatial coincident/tangent constraints, driving dimensions and spatial freedom analysis with viewport controls and reports.
- Axis guidance and sketch interaction updates, plus 3D line-fillet tooling.

Freedom is local/instantaneous, not proof of unrestricted finite motion. The historical fork analysis was bounded to 96 editable fit points; the migration uses the upstream native solver and its explicit workload limits. Unknown/conflicting states and final interaction qualification remain relevant.

### Import, export and notifications — experimental

- STEP and Parasolid export now ask which CAD bodies to write, using the current selection or visible CAD bodies by default. Reference scan meshes are excluded from this panel.
- Parasolid export preserves internal cavities through separate shell sides and bounded void regions. Regression checks cover one and two cavities; the selected PSU enclosure also reimports as a closed solid with two shells and unchanged volume.
- Dedicated Import / Export ribbon and persistent export notifications with copy-folder-path action and session notification history.
- Independent readers for supported NX `.prt` and Parasolid `.x_t`/`.x_b` representations; no installed NX is required. Unsupported/incomplete geometry is refused, and native source feature history is not reconstructed.
- Parasolid text export for supported closed CAD solids, including assembly/instance records and component grouping. Explicit body-subset export produces independent placed bodies.
- Named STEP assembly exchange, presented separately from native NX export.

Native NX `.prt` writing and binary Parasolid `.x_b` writing are not implemented. The current experimental Parasolid writer has failed direct NX acceptance even for a minimal single solid; it must not be treated as a validated manufacturing exchange route. Its internal tests also do not establish feature-history or shared-definition associativity. See [Parasolid limitations](docs/parasolid-export.md), [NX export research](docs/native-nx-export-research.md) and [Import / Export](docs/import-export-ui.md).

### Validation and release status

Focused local checks have been reported for move snapping, manipulator values/layout, shortcut import and SpaceMouse bindings. These do not establish that the complete modified tree passes upstream CI. A release must record its exact commit, checks, platform and remaining failures.

The 2026-11-17 fork-preparation run of `cargo xtask ci` stopped at its first `cargo fmt --check` step with Windows error 206 (filename or extension too long). The remaining CI gates did not run. This development snapshot must not be described as CI-passing.

No permission to redistribute a modified branded application is asserted here. The [Brand and Interface Licence](LICENSE-BRAND) remains applicable; any future downloadable build needs a separate distribution review. Keep personal designs, recordings, credentials, recovery copies and preferences out of source commits and release archives.

## Maintaining this file

Add user-visible changes under **Unreleased**. Link each change to its issue/commit when those exist. Record breaking changes, data-format effects and known limitations. At a qualified release, move the reviewed entries under the actual tag/date and retain a new Unreleased section; do not relabel unfinished requests as completed changes.
