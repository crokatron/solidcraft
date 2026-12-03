# Feature dialog memory coverage (0.54.1 migration)

Source audit: all **89 current top-level `dialogs::Kind` variants**, including compound forms. This inventories reusable creation/tool defaults, not a replay mechanism for editing arbitrary source objects. Native source values remain authoritative when an existing item is edited. Names, file paths, IDs, picks, datum references, per-edge assignments and computed preview caches never become cross-document defaults.

The shared version-1 preference record is explicitly allowlisted. Lengths detach to physical millimetres, angles to degrees; closed enum indices are range checked. Compound Shaft Spline maps use their actual field unit semantics. Scan alignment remembers only world/XZ/YZ targets; a named construction plane is not portable. Missing/invalid legacy fields preserve fresh defaults. The user can turn remembered values off.

Direct constructors audited: file-backed drawing, airfoil, linked design, package and Text now invoke the shared recall protocol after constructing a fresh form. Weld has a separate panel/event loop and now saves settings at its actual successful Done/New Bead boundaries. Geometry-dependent input rows are rebuilt through the original Joint/Joint Origin/Constrain helpers.

| Kind | Policy | Scope |
| --- | --- | --- |
| `Shell` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Dome` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Draft` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `OffsetPlane` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `AnglePlane` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `TangentPlane` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Scale` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `OffsetFaces` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Stock` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Pipe` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Emboss` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Sketch` | No reusable feature values | Reference-picking/action host only; no geometry references are remembered. |
| `ScaleInk` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `EditInk` | Native source/context authoritative | Width/color start from the actually selected ink strokes; stroke IDs and editable source values are not replayed from another design. |
| `Extrude` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Revolve` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Fillet` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Mirror` | No reusable feature values | Reference-picking/action host only; no geometry references are remembered. |
| `PatternRect` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `PatternCirc` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Loft` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Sweep` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Midplane` | No reusable feature values | Reference-picking/action host only; no geometry references are remembered. |
| `MeshEdit` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `MeshConvert` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `MeshReduce` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `MeshSectionStack` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Construct` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `ConstructAuto` | No reusable feature values | Reference-picking/action host only; no geometry references are remembered. |
| `PathPlane` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Split` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Thread` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Rib` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `DeleteFaces` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `ReplaceFace` | No reusable feature values | Reference-picking/action host only; no geometry references are remembered. |
| `BoundaryFill` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Align` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `ScanAlign` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Remove` | No reusable feature values | Reference-picking/action host only; no geometry references are remembered. |
| `PathPattern` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Material` | Owned/nested policy | Native selected material/library/editor state is authoritative; no cross-document material ID or edited source-record replay. |
| `Section` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Measure` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `TransformFace` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Move` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Hole` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Primitive` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Combine` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `FingerJoint` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `EditParam` | Native source/context authoritative | Expression belongs to the named current-document parameter; no previous parameter/value replay. |
| `Rename` | Native source/context authoritative | Name belongs to the selected native feature, never reused as a creation default. |
| `RenameGroup` | Native source/context authoritative | Name belongs to the selected timeline group, never replayed. |
| `ConfirmDelete` | Native source/context authoritative | Targets/dependencies are recomputed for the actual current selection. |
| `ChatContext` | No reusable feature values | Reference-picking/action host only; no geometry references are remembered. |
| `PluginPick` | No reusable feature values | Reference-picking/action host only; no geometry references are remembered. |
| `Assembly` | Owned/nested policy | Nested safe form settings in the shared whitelist; joint/occurrence IDs, Drive values, live poses and source-specific motion-link offsets remain attached to the selected native objects. |
| `Sheet` | Owned/nested policy | Nested feature whitelist; rule tables/selection, source edge overrides and DXF profiles remain document-owned. |
| `Surface` | Owned/nested policy | All tunable surface feature variants in the shared whitelist; per-edge continuity overrides remain attached to newly selected edges. |
| `SaveMesh` | Owned/nested policy | Module-owned export/slicer preferences (format, quality, slicer and output-folder policy), with fresh body selection. |
| `ViewNavigator` | Owned/nested policy | Module-owned view-gizmo preferences, including saved style/layout; not a CAD feature. |
| `UrdfExport` | Owned/nested policy | Module-owned remembered mimic and mesh-placement options; file paths/source objects are fresh. |
| `Package` | Owned/nested policy | Shared keep-history setting; fresh current-document body list, recalled after file-backed constructor. |
| `ViewDxf` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `InsertDrawing` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `InsertAirfoil` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `ShaftSpline` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `InsertDesign` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Plastic` | Owned/nested policy | Boss/Lip/Rest/SnapFit settings in the shared whitelist; Rules/Assign select document-owned rules afresh. |
| `Frame` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `EndCap` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Weld` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Dogbone` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `TabSlot` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `CellGrid` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `RotateMember` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `FrameTrim` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Gusset` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `FramePlate` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `CapturePosition` | Native source/context authoritative | Drafts describe the current pending moves/joints; no old transforms, expressions, names or target IDs are replayed. |
| `Appearance` | Owned/nested policy | Native selected appearance/library state is authoritative; favorites persist in the owned library preferences; no component IDs, texture/library record or live-preview replay. |
| `Motion` | Owned/nested policy | Reusable study steps/loop/speed and exploded-view scale in shared memory; configuration tables, tracks, poses and study IDs remain document-owned. |
| `Part` | Owned/nested policy | Reusable flip/modeled options in shared memory; library family/size/length indices are resolved from the current installed library. |
| `PartSize` | Owned/nested policy | Reusable modeled-thread option only; dimensions/library/source component are loaded from the actual selected part. |
| `Pulley` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `Text` | Native source/context authoritative | Last confirmation restored on direct open/create; native source content/style wins when editing. Apply repeats the creation template only within the current tool session. |
| `TextMove` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `SketchModify` | Owned/nested policy | Every tunable modify variant in the shared whitelist; Mirror has no settings; selected entities/frames are fresh. |
| `SketchIntersect` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |
| `SketchProject` | Shared explicit whitelist | Scalar/choice values only; fresh geometry inputs and transient caches. |

## Compound coverage

- Assembly: NewComponent activation; Joint type/flip/between-faces/angle/offsets/DOF-specific limits; Constrain rule/center/flip/offset/angle; JointOrigin frame/between-faces; coupling typed sizes/reversal; Cam follower/radius/flip; trace sampling mode/count; interference clearance; MotionLink ratio. Current joints, captured values, DOF IDs, study targets and document-specific offsets are selected/resolved afresh.
- Sheet: Perforate, Hem, Fold, Path, Flange, CornerJoin, Convert, Hardware and FlatPattern reusable values/options; Tab/Unfold/Refold have no extra dimension template. Rule/Recognize editors and export profiles remain native document/library state. Per-edge flank/segment/corner assignments are excluded.
- Surface: Offset, Stitch, Thicken, Extend, Fair, Match, Morph, Extrude, Revolve, Sweep, Loft, Blend, Boundary, Patch, Ruled, Trim and Untrim safe options. RefinedWeld/Unstitch/ReverseNormal/SplitFace are reference actions. Per-edge network overrides and picked axes remain references.
- Plastic: Boss, Lip, Rest, SnapFit values and catch direction. Rules/Assign remain current-document rule management.
- SketchModify: Scale, Offset, Move, Transform, rectangular/circular pattern, Fillet3d, Corner, Equation and Divide values. Mirror is reference-only. Equation source functions remain authored source, not stale coordinate geometry.

## Evidence and pending runtime gates

Existing area tests cover actual successful Dome OK and Weld New Bead, reopening on a fresh document with serialized preferences, inch conversion, empty geometry inputs and native-source caches. A compound matrix tests all newly covered form families through the same production completion-memory serializer, actual popup Cancel, fresh preference reload and bounded-choice rejection. These new cases are source-reviewed until the parent records a coherent current UI test run; no runtime pass is implied by this document.

Managers and editors deliberately reconstruct their current native records. This protects source text, material records, configuration tables, parameter values and pending move expressions from being overwritten by preferences from another design. Report windows/selection-only hosts have no reusable CAD feature dimensions.
