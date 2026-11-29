# mcp-cad-vehicle-gen

**Vehicle Studio**: a Windows desktop app (Tauri 2 + Rust + OpenCascade) that builds game-ready, parametric vehicle and machine models from photos of real machines. Claude drives it over MCP and through a built-in chat, and it exports straight to Unreal.

- [Design document](docs/DESIGN.md)
- [Design review notes](docs/DESIGN-REVIEW.md)

## Download

Every push to `main` builds a Windows installer on GitHub Actions and publishes it as the [latest release](https://github.com/trendlinepros-afk/mcp-cad-vehicle-gen/releases/latest). Run the `-setup.exe`. Installed copies check for a new release on start-up and offer **Update and restart**.

## Layout

| Path | What it is |
| --- | --- |
| `crates/vs-kernel` | The `Kernel` trait all geometry goes through, plus a pure-Rust preview kernel for tests |
| `crates/vs-project` | Project folders (one per machine), crash-safe writes |
| `crates/vs-scene` | The scene: jointed part tree, meshes, materials, posing (cylinders aim at their pins) |
| `crates/vs-parts` | Parametric generators; v0 has the excavator |
| `crates/vs-render` | wgpu studio renderer, shared by the viewport and headless renders |
| `crates/vs-viewport-web` | The viewport: `vs-render` compiled to WebAssembly for the app's canvas |
| `knowledge/` + `crates/vs-knowledge` | Built-in machinery knowledge base: articles, machine-class data, engineering calculators |
| `crates/vs-fit` | Photo matching: camera solve, machine masks, silhouette scores, overlays |
| `crates/vs-research` | Spec research by make/model (Claude API + web search), mapping specs onto parameters |
| `crates/vs-mcp` | `vehicle-studio-mcp`: the MCP server for Claude Desktop / Claude Code |
| `crates/vs-build` | Build on the OpenCascade worker with preview fallback (shared by app and MCP) |
| `crates/vs-occt` | OpenCascade kernel (our `cxx` bridge): fillets, chamfers, booleans, tessellation |
| `crates/vs-worker` | Geometry worker process that runs OpenCascade, isolated from the app |
| `app/` | Tauri 2 shell: React UI in `app/src`, Rust core in `app/src-tauri` |
| `.github/workflows/release.yml` | Test, then build and publish the Windows installer on every push to `main` |
| `.github/workflows/ci.yml` | Tests on pull requests and other branches |

## Use with Claude

- **Over MCP (no API key):** in the app, open Settings and copy the Claude Desktop config or the Claude Code command. Then ask Claude, for example: "Make a project for this pump skid from these photos", or "Research the specs for a <make> <model> excavator and build it".
- **Over the API:** add your key in Settings. The Research button on each machine then looks up its specs.

## Develop

Needs Rust (the version in `rust-toolchain.toml`), Node 22, `cargo install wasm-bindgen-cli --version 0.2.130`, and OpenCascade (Ubuntu: `apt install libocct-modeling-algorithms-dev`; elsewhere set `OCCT_INCLUDE_DIR` and `OCCT_LIB_DIR`). To use OpenCascade in a dev build, put `vs-worker` next to the app binary (`cargo build -p vs-worker`); without it the app falls back to the preview kernel.

```sh
cd app && npm install
npm run tauri dev        # run the app
cargo test --workspace   # from the repo root; renders land in target/renders/
```

## One-time setup: signed auto-update

Tauri's updater only installs releases signed with your own key. Until the key is set, releases still publish installers, but installed apps can't update themselves.

1. On any machine with Node: `npx @tauri-apps/cli signer generate -w vehicle-studio.key` (choose a password).
2. In the repo on GitHub, go to **Settings → Secrets and variables → Actions**:
   - **Secrets:** `TAURI_SIGNING_PRIVATE_KEY` = contents of `vehicle-studio.key`, and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = the password.
   - **Variables:** `TAURI_UPDATER_PUBKEY` = contents of `vehicle-studio.key.pub`.
3. Keep the private key safe and out of the repo. If it's lost, installed copies can't verify new updates.
