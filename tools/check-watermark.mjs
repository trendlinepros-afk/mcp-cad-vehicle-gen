// Tells whether a model was made with Vehicle Studio (docs/WATERMARK.md).
//
//   node tools/check-watermark.mjs pack.zip model.glb ...
//
// In a web page or on a server (Node 18 or newer), no other files needed:
//   import { checkWatermark } from "./check-watermark.mjs";
//   const r = await checkWatermark(await file.arrayBuffer());   // .zip or .glb
//   if (r.madeWithVehicleStudio) ...

const MIN = Math.fround(1e-4);
const ENOUGH = 64;
const SURE = 8;
/** No file inside a zip may unpack to more than this. */
const MAX_BYTES = 400e6;

function wanted(bits) {
  let h = Math.imul((bits & 0x7fffffff) >>> 1, 0x9e3779b1);
  h ^= h >>> 15;
  h = Math.imul(h, 0x85ebca77);
  h ^= h >>> 13;
  return (h >>> 16) & 1;
}

/** `positions`: Float32Arrays of coordinates. */
export function findPattern(positions) {
  const seen = new Set();
  const bits = new Uint32Array(1);
  const value = new Float32Array(bits.buffer);
  for (const list of positions) {
    for (const v of list) {
      if (!Number.isFinite(v) || Math.abs(v) < MIN) continue;
      value[0] = Math.abs(v);
      seen.add(bits[0]);
    }
  }
  let matching = 0;
  for (const b of seen) if ((b & 1) === wanted(b)) matching++;
  const n = seen.size;
  const sigma = n ? (2 * matching - n) / Math.sqrt(n) : 0;
  return { checked: n, matching, marked: n >= ENOUGH && sigma >= SURE };
}

/** Every vertex position in a .glb, as Float32Arrays, and its JSON. */
function readGlb(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (bytes.length < 20 || view.getUint32(0, true) !== 0x46546c67) throw new Error("not a .glb file");
  const jsonLength = view.getUint32(12, true);
  const json = JSON.parse(new TextDecoder().decode(bytes.subarray(20, 20 + jsonLength)));
  const bin = 28 + jsonLength;
  const positions = [];
  const used = new Set();
  for (const mesh of json.meshes ?? []) {
    for (const p of mesh.primitives ?? []) used.add(p.attributes?.POSITION);
  }
  for (const i of used) {
    const a = json.accessors?.[i];
    const v = json.bufferViews?.[a?.bufferView];
    // (Compressed or whole-number coordinates have lost the pattern.)
    if (!v || a.componentType !== 5126 || a.type !== "VEC3" || (v.buffer ?? 0) !== 0) continue;
    const start = bin + (v.byteOffset ?? 0) + (a.byteOffset ?? 0);
    const step = v.byteStride ?? 12;
    if (!(a.count > 0) || start + (a.count - 1) * step + 12 > bytes.length) continue;
    const out = new Float32Array(a.count * 3);
    for (let k = 0; k < a.count; k++) {
      for (let c = 0; c < 3; c++) out[k * 3 + c] = view.getFloat32(start + k * step + c * 4, true);
    }
    positions.push(out);
  }
  return { json, positions };
}

async function inflate(bytes) {
  const reader = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw")).getReader();
  const parts = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > MAX_BYTES) {
      await reader.cancel();
      throw new Error("a model in the zip is too large");
    }
    parts.push(value);
  }
  const out = new Uint8Array(size);
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

/** The .glb files in a zip. */
async function* modelsInZip(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let end = bytes.length - 22;
  while (end >= 0 && view.getUint32(end, true) !== 0x06054b50) end--;
  if (end < 0) throw new Error("the zip can't be read");
  let at = view.getUint32(end + 16, true);
  for (let left = view.getUint16(end + 10, true); left > 0; left--) {
    if (view.getUint32(at, true) !== 0x02014b50) throw new Error("the zip can't be read");
    const method = view.getUint16(at + 10, true);
    const packed = view.getUint32(at + 20, true);
    const nameLength = view.getUint16(at + 28, true);
    const name = new TextDecoder().decode(bytes.subarray(at + 46, at + 46 + nameLength));
    const local = view.getUint32(at + 42, true);
    at += 46 + nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
    if (!name.toLowerCase().endsWith(".glb")) continue;
    const start = local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);
    const data = bytes.subarray(start, start + packed);
    if (method !== 0 && method !== 8) throw new Error(`${name}: unknown zip method ${method}`);
    yield { name, data: method === 8 ? await inflate(data) : data };
  }
}

/**
 * `data`: a pack (.zip) or a model (.glb) as ArrayBuffer or Uint8Array.
 * Throws when the file can't be read.
 *
 * madeWithVehicleStudio: the tag or the pattern was found in any model.
 * models: for each .glb its name, `tag`, `pattern`, and the counts behind it.
 */
export async function checkWatermark(data) {
  const bytes = data instanceof Uint8Array ? data : new Uint8Array(data);
  const list = [];
  const look = (name, glb) => {
    const { json, positions } = readGlb(glb);
    const p = findPattern(positions);
    list.push({ name, tag: json.asset?.extras?.mark === "vs1", pattern: p.marked, checked: p.checked, matching: p.matching });
  };
  if (bytes[0] === 0x50 && bytes[1] === 0x4b) {
    for await (const m of modelsInZip(bytes)) look(m.name, m.data);
  } else {
    look("model", bytes);
  }
  return { madeWithVehicleStudio: list.some((m) => m.tag || m.pattern), models: list };
}

// From the command line.
if (typeof process !== "undefined" && process.argv?.[1]?.endsWith("check-watermark.mjs")) {
  const { readFile } = await import("node:fs/promises");
  for (const file of process.argv.slice(2)) {
    try {
      const r = await checkWatermark(await readFile(file));
      console.log(`${file}: ${r.madeWithVehicleStudio ? "made with Vehicle Studio" : "no mark"}`);
      for (const m of r.models) {
        console.log(`  ${m.name}: tag ${m.tag ? "yes" : "no"}, pattern ${m.pattern ? "yes" : "no"} (${m.matching} of ${m.checked} numbers)`);
      }
    } catch (e) {
      console.log(`${file}: can't be read (${e.message})`);
      process.exitCode = 1;
    }
  }
}
