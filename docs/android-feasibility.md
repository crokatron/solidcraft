# Android feasibility — FR-022

Research date: 2026-12-03. This assessment covers source inspection and primary documentation. **No Android build, device test, APK, browser qualification or mobile MCP connection has been completed.**

An Android version is technically plausible. The existing browser/PWA application is the shortest route to investigate, followed by a native Android shell if browser limits prevent the required workflow. Copying the Windows executable to Android will not work.

## Routes

| Route | Existing foundation | Remaining work | Assessment |
| --- | --- | --- | --- |
| Browser/PWA, computing on Android | Shared WASM engine/UI, WebGPU/WebGL2, manifest, service worker, browser files/recovery | Port custom workers, qualify touch/tools, measure memory and persistence | Recommended first prototype; unqualified |
| Native Android | Vendored eframe/winit expose Android activity support | Android entry point, SDK/NDK/ABI packaging, lifecycle, platform services, file and GPU/input adapters | Feasible engineering route; no app target exists |
| Remote workstation client | Windows app and MCP remain on the workstation | Choose and test remote interaction, network/authentication and file ownership | Retains desktop compute; not local Android execution |

[Winit's Android integration](https://docs.rs/winit/latest/winit/platform/android/) and [eframe's Android example](https://github.com/emilk/egui/blob/main/examples/hello_android/src/lib.rs) establish a library route, not SolidCraft compatibility. Winit requires an activity entry point and matching activity glue. This repository has no application `android_main` or Android packaging target. Vendored eframe has Android activity features and `NativeOptions::android_app`.

## Repository findings

- `apps/solidcraft-web/Cargo.toml`, `src/main.rs` and `Trunk.toml` define the shared browser build. WebGPU has a WebGL2 fallback. The manifest/service worker provide installation/offline infrastructure, not proof that every customized operation works offline.
- Browser `files.rs` uses a virtual file system and OPFS recovery; `disk.rs` supplies supported picker integration with input/download alternatives. `channel.rs` separates upstream stable/RC/edge storage. A fork prototype needs a distinct origin or storage namespace to protect other builds' recovery/settings.
- Browser `compute_worker.rs` handles Forms checks/previews/transforms. It is not a general scan-edit worker. `crates/kernel/src/par.rs` explicitly runs browser kernel jobs serially.
- Custom `scan_regions_ui.rs` and `scan_deviation_ui.rs` currently start native workers through `kernel_thread` (backed by `std::thread::Builder`). A browser worker adapter or another supported implementation is required. Rust's [WASM target documentation](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html) describes unavailable operating-system facilities. Compilation alone does not prove worker execution.
- `apps/solidcraft/Cargo.toml` and its entry point remain desktop-oriented: native file/IPC, keychain, launching/updating and window integrations need a platform audit. An Android library flag does not port those services.

## Practical limits

**Graphics and cores.** Local Android processing uses that device's CPU/GPU, not the workstation's RTX 3090. WebGPU availability depends on browser/device/driver; [Chrome's Android announcement](https://developer.chrome.com/blog/new-in-webgpu-121) does not establish universal coverage. Detect the actual adapter and test WebGL2 fallback. Extra cores do not parallelize the current serial browser kernel. Shared-memory WASM threading would require deliberate work and deployment isolation; see [cross-origin isolation](https://developer.mozilla.org/en-US/docs/Web/API/Window/crossOriginIsolated).

**Memory.** No universal safe facet count is established. From current MeshData types, one million unwelded triangles can require 72 MB of f64 positions, 12 MB of u32 indices, 72 MB of optional corner normals and 24 MB of UVs: 180 MB before colors, images, kernel/GPU buffers, indexes, changed undo buffers or worker copies. A decoded 4096×4096 RGBA image adds 64 MiB before additional copies. These are layout estimates, not measured peaks. Android can terminate memory-heavy processes, including apps using native allocations; consult [Android memory guidance](https://developer.android.com/topic/performance/memory-overview/) and [low-memory process termination](https://developer.android.com/topic/performance/issues/lmk). Measure actual device peaks and thermal behavior before promising BMW-scale scans.

**Input.** Shared touchscreen navigation and browser touch/pointer integration exist. Test lasso versus orbit ownership, pinch zoom, stylus, small handles, soft-keyboard dimensions, OK/Apply/Cancel, and touch alternatives to Ctrl/Shift/middle-click. Browser SpaceMouse Gamepad support exists; Android USB/wireless mapping and the user's device remain untested.

**Files.** Windows paths and OneDrive links do not become Android-accessible paths. Use browser-granted handles/input/downloads or native Android's [Storage Access Framework](https://developer.android.com/training/data-storage/shared/documents-files). Browser picker APIs need capability detection and user actions, as described in [Chrome's documentation](https://developer.chrome.com/docs/capabilities/web-apis/file-system-access). Test OBJ/MTL/image sidecars, assembly dependencies, retained textures, exports and reopening. OPFS is origin storage, not a user-controlled backup; qualify quota, eviction and process-death recovery. The development server currently binds loopback. A workstation LAN HTTP address is not equivalent to secure localhost on the phone.

**MCP.** Browser `src/api.rs` exposes promise-based `window.solidcraft` control; `crates/mcp-server` implements JSON-RPC over stdio. These are different transports. The mobile page does not launch the Windows executable, inherit its connector or expose desktop files. A mobile MCP route needs a designed host/bridge, authentication and connection lifecycle. Qualify basic local editing first, then demonstrate an explicit agent transport separately.

## Prototype gate

1. Select one Android tablet and one lower-memory phone. Record OS/browser/GPU/driver/RAM and use isolated prototype storage. This research task creates no platform package or deployment.
2. Build the browser target separately after the desktop update is stable. Exercise WebGPU and forced WebGL2, touch and hardware keyboard. Resolve custom worker paths without blocking interaction.
3. Test public-safe 50k, 250k and 1M-triangle fixtures, including textured OBJ sidecars and holes. Record load, orbit/picking, delete/isolate/undo, remesh, deviation/probe and save/reopen timings, peak memory and sustained thermal behavior. Stop increasing size on process death, data loss or unacceptable interaction; publish limits per device.
4. Verify background/resume, forced process termination/recovery, storage failure diagnostics and export/reimport topology/appearance. Confirm explicit downloads remain accessible.
5. Pass sketch constraints/dimensions and manipulator workflows with touch alternatives. Separately demonstrate the chosen MCP connection, a reversible command and session isolation.
6. Only then label the exact tested device/browser and supported subset. Investigate a native APK if a required browser capability fails; that is a separate implementation scope.

FR-022 is **researched; prototype pending**. Desktop parity and practical maximum scan size remain unestablished.
