// Packs the MCP server into a Claude Desktop extension (.mcpb) with the
// official tool, which also checks the manifest. Run from the repo root
// after the server (and the geometry worker) are staged in app/src-tauri:
//   VERSION=0.1.2 node scripts/make-mcpb.mjs out.mcpb
import { execSync } from "node:child_process";
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const MCPB = "@anthropic-ai/mcpb@2.1.2";
const app = "app/src-tauri";
const triple = "x86_64-pc-windows-msvc";
const out = resolve(process.argv[2] ?? "vehicle-studio.mcpb");
const version = process.env.VERSION;
if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) throw new Error(`bad VERSION: ${version}`);

const dir = mkdtempSync(join(tmpdir(), "mcpb-"));
mkdirSync(join(dir, "server"));
const manifest = JSON.parse(readFileSync(`${app}/mcpb/manifest.json`, "utf8"));
manifest.version = version;
writeFileSync(join(dir, "manifest.json"), JSON.stringify(manifest, null, 2));
copyFileSync(`${app}/icons/icon.png`, join(dir, "icon.png"));
copyFileSync(`${app}/binaries/vehicle-studio-mcp-${triple}.exe`, join(dir, manifest.server.entry_point));
const worker = `${app}/binaries/vs-worker-${triple}.exe`;
if (process.env.BUNDLE_OCCT === "true" && existsSync(worker)) {
  copyFileSync(worker, join(dir, "server/vs-worker.exe"));
  cpSync(`${app}/occt`, join(dir, "server/occt"), { recursive: true });
  // The licence texts travel with the OpenCascade libraries.
  cpSync(`${app}/licenses`, dir, { recursive: true });
}
copyFileSync("LICENSE.txt", join(dir, "LICENSE.txt"));
copyFileSync("THIRD-PARTY-LICENSES.md", join(dir, "THIRD-PARTY-LICENSES.md"));
const run = (args) => execSync(`npx --yes ${MCPB} ${args}`, { stdio: "inherit" });
run(`validate "${join(dir, "manifest.json")}"`);
run(`pack "${dir}" "${out}"`);
