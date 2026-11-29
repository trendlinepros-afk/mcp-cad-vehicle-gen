# Working on this repo

- Commit and push straight to `main`: the owner wants every change released right away. Each push to `main` (except docs/Markdown-only changes) runs `.github/workflows/release.yml`, which tests, builds the Windows installer and publishes it as the latest GitHub Release.
- Before pushing, run: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy --target wasm32-unknown-unknown -p vs-viewport-web -- -D warnings`, `cargo test --workspace`, and `npm run build` in `app/` (needs `wasm-bindgen-cli` 0.2.130). A red build means no release.
- OpenCascade is needed to build `vs-occt`/`vs-worker` (Ubuntu: `apt install libocct-modeling-algorithms-dev`). Windows release builds compile OCCT 7.8.1 in CI (cached).
- Look at `target/renders/*.png` after changing geometry or the renderer; the golden test writes them.
- Textures: `vs-texture` unwraps, bakes and pulls CC0 textures from ambientCG / Poly Haven (cached in `target/texture-library` for tests; set `VS_TEXTURE_ONLINE=1` to let the golden test download). `cargo run --release -p vs-texture --example bake_excavator` bakes the default machine; `baked_*.png` renders show the result.
- The Rust toolchain is pinned in `rust-toolchain.toml`. Bump it on purpose, not by accident.
- Design: `docs/DESIGN.md`; open points: `docs/DESIGN-REVIEW.md`.
