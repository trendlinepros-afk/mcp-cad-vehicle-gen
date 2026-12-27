# mcp-cad-vehicle-gen

**Vehicle Studio**: a Windows desktop app (Tauri 2 + Rust + OpenCascade) that builds game-ready, parametric vehicle and machine models from photos of real machines. Claude drives it over MCP and through a built-in chat, and it exports straight to Unreal.

- [Design document](docs/DESIGN.md)
- [Design review notes](docs/DESIGN-REVIEW.md)
- [Free public version: what is done and open](docs/FREE-RELEASE.md)

## Download

Every push to `main` builds a Windows installer on GitHub Actions and publishes it as the [latest release](https://github.com/trendlinepros-afk/mcp-cad-vehicle-gen/releases/latest). Run the `-setup.exe`. Installed copies check for a new release on start-up and offer **Download and install**.

## Licence

Vehicle Studio is free for **non-commercial use** only: see [LICENSE.txt](LICENSE.txt). Exported machines carry [a mark](docs/WATERMARK.md) that shows they were made with it. Problems are reported on [Discord](https://discord.gg/Nbzq9k9Hc3).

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
| `crates/vs-mark` | The mark in every exported machine |
| `crates/vs-mcp` | `vehicle-studio-mcp`: the MCP server for Claude Desktop / Claude Code |
| `crates/vs-build` | Build on the OpenCascade worker with preview fallback (shared by app and MCP) |
| `crates/vs-occt` | OpenCascade kernel (our `cxx` bridge): fillets, chamfers, booleans, tessellation |
| `crates/vs-worker` | Geometry worker process that runs OpenCascade, isolated from the app |
| `app/` | Tauri 2 shell: React UI in `app/src`, Rust core in `app/src-tauri` |
| `.github/workflows/release.yml` | Test, then build and publish the Windows installer on every push to `main` |
| `.github/workflows/ci.yml` | Tests on pull requests and other branches |

## Use with Claude or ChatGPT

- **With your own Claude or ChatGPT (no API key):** in the app, open Settings. **Add to Claude Desktop** installs the connector in Claude; the guides there cover Claude and the ChatGPT desktop app, and **Test connection** says what is wrong. Then ask, for example: "Make a project for this pump skid from these photos", or "Research the specs for a <make> <model> excavator and build it".
- **With a Claude API key (optional, costs money):** add your key in Settings. The chat box on each machine then answers directly, and the Research button looks up specs. Each run stops at a spending limit you set.

## Develop

Needs Rust (the version in `rust-toolchain.toml`), Node 22, `cargo install wasm-bindgen-cli --version 0.2.130`, and OpenCascade (Ubuntu: `apt install libocct-modeling-algorithms-dev`; elsewhere set `OCCT_INCLUDE_DIR` and `OCCT_LIB_DIR`). To use OpenCascade in a dev build, put `vs-worker` next to the app binary (`cargo build -p vs-worker`); without it the app falls back to the preview kernel.

```sh
cd app && npm install
npm run tauri dev        # run the app
cargo test --workspace   # from the repo root; renders land in target/renders/
```

## One-time setup: signed auto-update

The app updates itself from this repository's latest release over https, without checking a signature. Tauri's own updater checks one, but needs your key. This makes signed releases; the app's update button still has to be switched to it (see [FREE-RELEASE.md](docs/FREE-RELEASE.md)).

1. On any machine with Node: `npx @tauri-apps/cli signer generate -w vehicle-studio.key` (choose a password).
2. In the repo on GitHub, go to **Settings → Secrets and variables → Actions**:
   - **Secrets:** `TAURI_SIGNING_PRIVATE_KEY` = contents of `vehicle-studio.key`, and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = the password.
   - **Variables:** `TAURI_UPDATER_PUBKEY` = contents of `vehicle-studio.key.pub`.
3. Keep the private key safe and out of the repo. If it's lost, installed copies can't verify new updates.
