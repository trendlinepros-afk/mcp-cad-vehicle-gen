# Vehicle Studio: design review notes

Open points found while reading [DESIGN.md](DESIGN.md). None of them changes the key decisions; each is something to settle in phase 1 before code depends on it.

## Needs a decision or a spike

1. **OCCT linking vs. the LGPL note. Decided:** we don't use `opencascade-rs`. Our own small `cxx` bridge (`crates/vs-occt`) links OCCT **dynamically**. Release CI builds OCCT 7.8.1 from source as shared libraries (core modules only, with exceptions kept on so failures surface as errors) and caches the build. The DLLs ship as app resources. Linux development uses the distro packages (7.6).
2. **Embedding the wgpu viewport in a Tauri window. Decided:** the renderer (`crates/vs-render`) is one wgpu codebase that runs in two places. In the app it is compiled to WebAssembly (`crates/vs-viewport-web`) and draws into a canvas in the web view, using WebGPU in WebView2 and falling back to WebGL2. Natively it renders offscreen, for golden-render tests now and for the `render.view` tool and compare scoring later. This avoids juggling native child windows over the web view (resize, DPI, focus) and keeps the renderer in Rust, as the design decided.
3. **Worker-process boundary. Done:** `vs-worker` links OCCT and builds a whole machine per request (JSON lines over stdin/stdout). The app never loads OCCT. If the worker is missing, crashes, or runs past 60 s, the app kills it, builds with the preview kernel, says so in the UI, and starts a fresh worker on the next request. A B-rep cache keyed by parameter hash comes next (`to_brep`/`from_brep` already exist).
4. **UCX collision through glTF.** UCX_ naming is an FBX import convention. Check whether Unreal's Interchange glTF importer honours UCX_ meshes in the engine version the game uses. If it doesn't, ship collision as a sidecar (a separate glTF or JSON hulls) plus a small editor import script.
5. **FBX exporter.** There's no mature licence-clean FBX writer in Rust (the Autodesk SDK is proprietary). Plan to export glTF only unless a hard need for FBX appears.

## Clarifications worth adding to the spec

- **IoU ≥ 0.92 depends on the segmentation mask.** Photos with occlusion, dirt piles or cropped edges need masked-out regions (user-paintable on the photo board) so the score doesn't penalize the model for what the photo hides.
- **Kinematics solver.** Excavator linkages (the bucket four-bar, cylinder stroke limits) need a small closed-loop solver, not just a tree of hinges. Name it as a component in §4.
- **Undo across the tool surface.** Every mutating MCP tool should create exactly one history step; a match-loop round that sets many parameters should be grouped into one named step.
- **MCP over local HTTP.** Bind to 127.0.0.1 only, require the per-install token, and check the Origin header to block browser-based requests (DNS-rebinding protection).
- **Source of `Tools/blender`.** The excavator port in phase 2 needs those scripts in, or reachable from, this repo.
