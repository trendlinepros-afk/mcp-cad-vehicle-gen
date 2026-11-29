# Working on this repo

- Commit and push straight to `main`: the owner wants every change released right away. Each push to `main` (except docs/Markdown-only changes) runs `.github/workflows/release.yml`, which tests, builds the Windows installer and publishes it as the latest GitHub Release.
- Before pushing, run: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `npm run build` in `app/`. A red build means no release.
- The Rust toolchain is pinned in `rust-toolchain.toml`. Bump it on purpose, not by accident.
- Design: `docs/DESIGN.md`; open points: `docs/DESIGN-REVIEW.md`.
