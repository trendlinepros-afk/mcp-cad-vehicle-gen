// Stamps the release version (and, when the signing key is configured, the
// updater public key) into tauri.conf.json before the CI release build.
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const path = "app/src-tauri/tauri.conf.json";
const conf = JSON.parse(readFileSync(path, "utf8"));
const version = process.env.VERSION;
if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) throw new Error(`bad VERSION: ${version}`);
conf.version = version;

const pubkey = (process.env.UPDATER_PUBKEY ?? "").trim();
if (process.env.HAS_SIGNING_KEY === "true" && pubkey) {
  conf.bundle.createUpdaterArtifacts = true;
  conf.plugins.updater.pubkey = pubkey;
  console.log(`version ${version}, auto-update artifacts ON`);
} else {
  console.log(`version ${version}, auto-update artifacts OFF (signing key or public key not configured)`);
}
// The full licence texts, collected in CI (tools/third_party.py --texts).
if (existsSync("app/src-tauri/licenses/THIRD-PARTY-LICENSE-TEXTS.txt")) {
  conf.bundle.resources["licenses/THIRD-PARTY-LICENSE-TEXTS.txt"] = "THIRD-PARTY-LICENSE-TEXTS.txt";
  console.log("bundling the third-party licence texts");
}
const externalBin = [];
if (process.env.BUNDLE_MCP === "true") {
  // The MCP server Claude Desktop / Claude Code launch, beside the app.
  externalBin.push("binaries/vehicle-studio-mcp");
  console.log("bundling the MCP server");
}
if (process.env.BUNDLE_OCCT === "true") {
  // The OpenCascade geometry worker installs beside the app; its DLLs go in
  // the resource folder's occt/ (the app puts that folder on the worker's PATH).
  externalBin.push("binaries/vs-worker");
  Object.assign(conf.bundle.resources, { "occt/*": "occt/" });
  console.log("bundling the OpenCascade worker");
}
if (externalBin.length) conf.bundle.externalBin = externalBin;
writeFileSync(path, JSON.stringify(conf, null, 2) + "\n");
