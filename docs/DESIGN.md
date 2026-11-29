# Vehicle Studio: design document

A Windows desktop app for building game-ready vehicle and machine models from photos of real machines. Claude drives it over MCP, and the owner refines the result in a built-in AI chat. Its output must beat what we get today from headless Blender scripts.

## 1. Goal and the one key decision

**Goal:** drop in photos of a real machine (an excavator, a dozer, a wash plant) and get a CAD-grade, game-ready model: real proportions, separate moving parts with correct pivots, chamfered edges, real bolts/hoses/rails, LODs and collision, exported straight to Unreal. Then ask the chat for changes ("longer stick", "move the right mirror to the handrail", "darker orange") and see them applied live.

**Key decision: parametric construction, not AI mesh generation.** Single-image-to-3D AI models produce lumpy, unusable meshes with no parts, no pivots and no clean edges. The approach that already works for Dirt Digger, and that this app does better than headless Blender, is:

1. Claude reads the photos and writes a **machine spec**: class, real dimensions (from the photo plus known class proportions and public spec sheets), a parts list, colours sampled from the photo.
2. The app builds the machine from a **library of parametric parts** (tracks, booms, sticks, buckets, cylinders, cabs, guards, hoses, ladders, rails, bolts, lights, mirrors) on a real CAD geometry kernel.
3. The app **renders the model from the photo's camera angle and compares** the two (silhouette overlap, key-point positions, colour). Claude reads the comparison and adjusts parameters, and the loop repeats until the match passes a threshold.

## 2. Why it beats headless Blender

- **Closed visual loop:** headless Blender is blind; we write a script, render, look, rewrite. The studio renders after every change and scores the match against the photo automatically.
- **CAD-grade geometry:** a B-rep kernel (OpenCascade) does real fillets and chamfers on any edge, robust booleans and exact dimensions. Blender's bevels and booleans break on complex parts.
- **Machine-aware parts:** parts know what they are. A cylinder knows its two pins and its stroke; a boom knows its hinge; tracks know gauge, pitch and grouser count. Changing one dimension re-solves the whole kinematic chain, so pivots never drift.
- **Built-in checks:** motion clearance sweeps through full travel (rods, hoses, mirrors, grab handles), polycount budgets, open-pipe exhausts, a no-branding check (text/logo detection in textures), mirror facing. All the checks we run by hand today.
- **One-click Unreal export:** each part as its own mesh with the pivot at the real hinge, UCX collision, LOD chain, materials named for our Unreal material library, and a spec JSON the game reads.
- **A real chat with memory of the model:** the chat edits the parametric tree, so "make the boom 10% longer" is one parameter, not a script rewrite.

## 3. What the user sees

- **Project view:** a machine library (one project per machine), each with its photos, spec, versions and exports.
- **Photo board:** drop photos and mark the view angle. Claude proposes camera, scale and key points (pins, track ends, cab corners); the user can drag to correct them.
- **3D viewport:** PBR real-time render (studio lighting like our catalog photos), orbit, part selection, X-ray, motion sliders for every hinge and cylinder, a clearance heat-map.
- **Pins (issue marking):** click any spot on the machine and choose *Drop pin here* to note what's wrong. Each pin is attached to the part it's on (part name plus a point in that part's frame), so it follows the part as the machine moves or is rebuilt. Pins are numbered and colour-coded by status (open, planned, fixed, won't fix), and clicking one flies the camera to it. They're saved in the project (`pins.json`), so the built-in chat and Claude over MCP see the same pins. Claude can list them, get a close-up render of each (an unobstructed angle is found automatically), write a fix plan, mark pins fixed, and drop its own pins to point things out.
- **Compare view:** the photo and the render at the same camera, side by side or overlaid, with the match score per region.
- **Parts tree and properties:** every part and parameter editable by hand too.
- **AI chat panel:** talk to Claude about the model. It answers and edits; every change is a named, undoable step.
- **Checks panel:** clearance, budget, branding, mirrors, pivots, each with pass/fail and a jump-to.
- **Export:** to the game repo's Content folder (FBX/glTF + UCX + LODs + spec JSON + a provenance line), plus catalog photo renders.

## 4. Architecture

- **Shell:** Tauri 2 (Rust core + TypeScript/React UI), the same stack as our launcher: small signed installers, auto-update, native performance, one toolchain we already ship.
- **All Rust, with OpenCascade as the CAD kernel.** The app, parametric engine, part generators, MCP server and chat client are Rust. The geometry kernel is OpenCascade (OCCT, C++) called directly from Rust through safe bindings: start from `opencascade-rs` and extend it with our own `cxx` bridge for the OCCT calls it lacks (fillets/chamfers on selected edges, sweeps, lofts, shelling, booleans, tessellation control). No Python anywhere. (Pure-Rust kernels such as Truck and Fornjot were considered and rejected: their fillets and booleans aren't reliable enough yet for CAD-grade machines. Revisit them later behind the same kernel trait.)
- **Kernel trait:** all geometry goes through one Rust `Kernel` trait (make solid, fillet, chamfer, boolean, sweep, tessellate, measure), so the kernel can be swapped or extended without touching part code. Manifold (Rust bindings) for fast mesh booleans after tessellation, meshopt for LODs.
- **Parametric engine:** a dependency graph in Rust (part nodes plus constraints: hinge axes, pin-to-pin distances, mates, kinematic chains). Re-evaluates only what changed; OCCT builds run in a pool of isolated worker processes (one crash or hang never takes the app down), cached by parameter hash so edits feel instant.
- **Part library:** versioned Rust part generators (one crate per family: excavators, dozers, loaders, trucks, trailers, wash plants), each with typed parameters (serde), pivots/sockets, LOD rules, a material slot plan, unit tests and a golden-render test. The machine proportions and logic in our `Tools/blender` scripts are ported to Rust as the first library.
- **Renderer:** wgpu PBR viewport for interaction, with studio lighting matching our catalog photos; a GPU path-traced pass for compare views and catalog renders.
- **Vision:** Claude vision for spec extraction and comparison, plus local models in Rust via ONNX Runtime (`ort`): a SAM-class segmentation model for silhouettes, a key-point camera solver, linear-space colour sampling.
- **AI chat:** default model Claude Opus 5.5 (`claude-opus-5-5`), adaptive thinking, streaming, tool use against the same MCP tools. Under the chat box sits a model dropdown listing every Claude model available to the API key, filled live from the Anthropic Models API (so new models appear automatically) with Opus 5.5 pre-selected and remembered per project. The owner's API key lives in the Windows credential store.
- **Machinery knowledge base:** built into the app (`knowledge/` articles plus `crates/vs-knowledge`). It covers how heavy equipment really works and what its parts look like: hydraulics (pumps, valves, cylinders, motors, hoses), joints and linkages (closed loops, which joints are driven and which are passive), engines and aftertreatment, drivetrains, tracks, tyres, cabs, access and safety parts, fabrication, wear and weathering, branding removal, and every machine type. It also holds machine-class data (kinematic chains, required assemblies, typical proportions by operating weight) and engineering calculators (cylinder force and speed, hydraulic power, engine torque, ground pressure, travel speed). Claude reads it in the chat and over MCP. Generators and checks use the data and calculators, so models obey real mechanics: cylinder strokes must fit, forces must match spec sheets, and every moving joint gets hoses.
- **MCP server:** `vehicle-studio-mcp`, installed beside the app (stdio; local HTTP with a per-install token later). Claude Desktop or Claude Code drives it exactly like the built-in chat. It works on the same project folders, and the open app reloads Claude's edits live. The app works fully either way: over the Claude API, over MCP, or both.
- **Custom equipment family:** for anything without a dedicated generator, Claude assembles the machine from CAD parts: boxes, cylinders, spheres, extruded profiles and tubes, each with fillets, materials, a parent and an optional hinge. Dedicated generators (excavator now; generator sets, pumps and others to follow) give more realism and fewer steps.
- **Storage:** a project folder per machine: spec JSON, parameter tree, photos, versions (git-friendly text with content-hashed binary caches), exports. Autosave every change, crash recovery, and full undo history kept on disk.

## 5. MCP tools (the API Claude plugs into)

All actions the UI can do are MCP tools, so an outside agent and the built-in chat use the same surface:

- `project.open` / `create` / `list`, `photos.add`, `photos.set_camera`, `photos.keypoints`
- `spec.get` / `set` (class, dimensions, colours, parts list)
- `parts.list_library`, `parts.add`, `parts.set_param`, `parts.remove`, `parts.mate`, `tree.get`
- `render.view(camera)` returns an image; `compare.score(photo)` returns overlap, key-point error and colour error per region, plus an overlay image
- `motion.set(joint, value)`, `checks.run(['clearance','budget','branding','mirrors','pivots'])`
- `material.set(part, base_color, roughness, wear_rule)`
- `list_pins`, `get_pin` (with close-up and context renders), `update_pin` (plan, status), `add_pin`
- `history.undo` / `redo` / `list`, `export.unreal(target_dir)`, `export.catalog_photos`
- `knowledge.search(query)`, `knowledge.article(id)`, `knowledge.class(id)` (kinematic chain, required assemblies), `knowledge.typical(class, weight)`, `calc.*` (cylinder, hydraulic power, torque, ground pressure, travel speed)

Every tool returns structured JSON plus, where useful, an image, so Claude can see and measure each step.

## 6. Photo-to-model pipeline

Any machine or piece of equipment works: excavators and other earthmovers, generator sets, pump systems, compressors, light towers, anything motorised. **Photos are enough.** A make and model are optional; when they're given, the app first looks up the real specifications and builds to them. Either way, all branding is removed: make and model stay in the project's metadata and never reach geometry, materials or exports, and part and material names containing them are rejected.

0. **Research (only with a make and model):** Claude finds the manufacturer's spec sheet (dealer and rental sheets only for gaps) and records every value with its source URL and verbatim quote. Standard keys cover common dimensions; anything else goes in free-form extras (flange sizes, radiator dimensions...). This runs either inside the app through the Claude API (key in the Windows credential store) or through Claude Desktop / Claude Code over MCP, where Claude uses its own web tools and writes the spec with `set_spec`. No API key is needed in MCP mode.
1. **Read:** Claude identifies the class and the views, and writes the spec (with confidence per number). Known references fix scale: track length, a 1.8 m operator, a standard bucket.
2. **Camera:** the user confirms or drags key points; the solver estimates camera and scale per photo.
3. **Build:** the parametric assembly is generated from the spec using library parts.
4. **Match loop:** render at each photo camera, then score silhouette IoU, key-point error and colour delta. Claude adjusts parameters and repeats, up to N rounds or until the score threshold.
5. **Detail pass:** bolts, hoses, rails, lights, plain panels with no decals, grime rules (where physics puts dirt).
6. **Checks:** clearance, budget, branding, mirrors, pivots. Must all pass before export.
7. **Review:** the owner looks, chats changes, approves, exports.

## 7. Quality bar (how we know it is better than headless Blender)

- Silhouette IoU to each reference photo of at least **0.92** at the photo's camera; key-point error under **2%** of machine length.
- Every visible edge chamfered or filleted (no razor edges); bolts/hoses/rails as real geometry.
- Pivots exactly at hinge pins; full-travel motion with **zero** clearance clashes.
- **40–100k triangles** per machine (configurable), LOD chain plus UCX collision.
- No text or logos in any texture or mesh (automated check).
- **Benchmark:** rebuild our 20 t and 75 t excavators from photos and beat our current Blender versions on IoU, clashes and the owner's side-by-side review.

## 8. Build plan (phases)

1. **Foundations:** Tauri shell, OCCT kernel, viewport, project files, the installer and auto-update.
2. **Parametric core and part library v1:** port the excavator family from `Tools/blender`, plus motion and clearance checks.
3. **MCP server and chat:** all tools, Claude API chat, undo history.
4. **Photo pipeline:** camera solve, compare scoring, the automatic match loop.
5. **Export:** Unreal FBX/glTF with UCX, LODs, spec JSON, catalog renders.
6. **Library expansion:** dozers, loaders, trucks, trailers, wash plants, cranes.
7. **Polish:** performance, crash safety (autosave, recovery), docs, the benchmark report.

## 9. Installer and repo

- GitHub repo with CI building a signed Windows installer (NSIS/MSI via Tauri bundler), auto-update from GitHub Releases, code signing with the existing Azure Artifact Signing account once ready.
- The Claude API key and any secrets live in the Windows credential store, never in files or the repo.
- The MCP server is listed in the app's settings with copy-paste config for Claude Code and Claude Desktop.

## 10. Decisions (made) and risks

- **Decided:** Tauri 2 and an all-Rust codebase; OpenCascade as the CAD kernel called from Rust (`opencascade-rs` plus our own `cxx` bridge) behind a swappable `Kernel` trait; Rust part generators; wgpu viewport; ONNX Runtime for local vision; Claude Opus 5.5 as the default chat model with a dropdown of every available model under the chat; glTF 2.0 as the primary Unreal export (FBX only through a licence-clean exporter); Windows first, signed installer, auto-update from GitHub Releases.
- **Robustness rules:** every geometry build runs in an isolated worker process with a timeout; every part generator has unit tests and a golden-render test in CI; autosave after every change; every MCP tool validates its inputs and returns structured errors; the app is usable offline except for the chat and vision calls.
- **Risk: OCCT bindings work.** `opencascade-rs` covers the basics; budget phase-1 time to add the bridge calls we need, each with a test. The `Kernel` trait keeps that work contained.
- **Risk: single-photo ambiguity.** The spec falls back on class proportions and real spec sheets, and asks for a second view when confidence is low.
- **Licensing:** OCCT is LGPL and linked dynamically (fine); the Rust crates used are MIT/Apache; no proprietary SDKs.
