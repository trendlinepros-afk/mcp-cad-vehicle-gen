// Builds the viewport (crates/vs-viewport-web) to WebAssembly and generates
// its JS bindings into src/viewport/pkg. Needs the wasm32 target (from
// rust-toolchain.toml) and wasm-bindgen-cli matching the crate's pinned version.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const root = join(app, "..");
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });

const pinned = readFileSync(join(root, "crates/vs-viewport-web/Cargo.toml"), "utf8").match(
  /wasm-bindgen = "=([\d.]+)"/,
)[1];
let installed = "";
try {
  installed = execFileSync("wasm-bindgen", ["--version"], { encoding: "utf8" }).trim().split(" ")[1];
} catch {
  throw new Error(`wasm-bindgen CLI not found. Install it: cargo install wasm-bindgen-cli --version ${pinned}`);
}
if (installed !== pinned) {
  throw new Error(`wasm-bindgen CLI is ${installed}, crate pins ${pinned}: cargo install wasm-bindgen-cli --version ${pinned}`);
}

// Keep wasm custom sections (strip = true in the workspace profile drops them).
run("cargo", [
  "build", "--release", "--target", "wasm32-unknown-unknown", "-p", "vs-viewport-web",
  "--config", "profile.release.strip=\"debuginfo\"",
]);
run("wasm-bindgen", [
  "--target", "web",
  "--out-dir", join(app, "src/viewport/pkg"),
  join(root, "target/wasm32-unknown-unknown/release/vs_viewport_web.wasm"),
]);
