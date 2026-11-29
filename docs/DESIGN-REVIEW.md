# Vehicle Studio: design review notes

Open points found while reading [DESIGN.md](DESIGN.md). None of them changes the key decisions; each is something to settle in phase 1 before code depends on it.

## Needs a decision or a spike

1. **OCCT linking vs. the LGPL note.** `opencascade-rs` builds OCCT from source through `occt-sys` and links it statically by default. §10 says "linked dynamically", so we need to build OCCT as DLLs ourselves (or patch `occt-sys`) and ship them beside the exe. Decide this in phase 1, because it shapes the build and the installer.
2. **Embedding the wgpu viewport in a Tauri window.** Tauri's UI is a WebView2 page, and wgpu can't draw into it directly. The options are: (a) a native child window/surface under a transparent region of the webview, (b) rendering offscreen and streaming frames to the page (adds latency), or (c) WebGPU inside the webview with the renderer compiled to wasm. Option (a) is the usual choice on Windows but needs care with resize, DPI and input focus. Worth a spike in week 1.
3. **Worker-process boundary.** OCCT shapes can't be shared between processes. Workers should return tessellated meshes plus a serialized B-rep (BinTools) for the cache, keyed by parameter hash. The main process then never links OCCT itself, which also keeps the crash isolation clean.
4. **UCX collision through glTF.** UCX_ naming is an FBX import convention. Check whether Unreal's Interchange glTF importer honours UCX_ meshes in the engine version the game uses. If it doesn't, ship collision as a sidecar (a separate glTF or JSON hulls) plus a small editor import script.
5. **FBX exporter.** There's no mature licence-clean FBX writer in Rust (the Autodesk SDK is proprietary). Plan to export glTF only unless a hard need for FBX appears.

## Clarifications worth adding to the spec

- **IoU ≥ 0.92 depends on the segmentation mask.** Photos with occlusion, dirt piles or cropped edges need masked-out regions (user-paintable on the photo board) so the score doesn't penalize the model for what the photo hides.
- **Kinematics solver.** Excavator linkages (the bucket four-bar, cylinder stroke limits) need a small closed-loop solver, not just a tree of hinges. Name it as a component in §4.
- **Undo across the tool surface.** Every mutating MCP tool should create exactly one history step; a match-loop round that sets many parameters should be grouped into one named step.
- **MCP over local HTTP.** Bind to 127.0.0.1 only, require the per-install token, and check the Origin header to block browser-based requests (DNS-rebinding protection).
- **Source of `Tools/blender`.** The excavator port in phase 2 needs those scripts in, or reachable from, this repo.
