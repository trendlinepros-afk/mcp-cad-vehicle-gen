/** What draws the 3D view on this PC. */
export interface Graphics {
  /** The engine offers WebGPU, which the 3D view needs (on Windows: a
   * graphics card and driver with DirectX 12). */
  works: boolean;
  /** The graphics card's name, as far as the engine tells. */
  name: string;
  /** Drawn by the processor, not a graphics card: right but slow. */
  software: boolean;
}

/** The parts of WebGPU used here (not in this TypeScript's DOM types). */
interface Gpu {
  requestAdapter(): Promise<{ info?: { vendor?: string; architecture?: string; isFallbackAdapter?: boolean } } | null>;
}

const SOFTWARE = /swiftshader|llvmpipe|software|basic render/i;

/** The card's full name comes from WebGL, which gives more than WebGPU. */
function cardName(): string | null {
  const gl = document.createElement("canvas").getContext("webgl2");
  if (!gl) return null;
  const ext = gl.getExtension("WEBGL_debug_renderer_info");
  const name = String(gl.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
  gl.getExtension("WEBGL_lose_context")?.loseContext();
  return name;
}

async function look(): Promise<Graphics> {
  let name: string | null = null;
  let adapter: Awaited<ReturnType<Gpu["requestAdapter"]>> = null;
  try {
    name = cardName();
    adapter = (await (navigator as { gpu?: Gpu }).gpu?.requestAdapter()) ?? null;
  } catch {
    // Told by what stayed empty.
  }
  const info = adapter?.info;
  name ??= [info?.vendor, info?.architecture].filter(Boolean).join(" ") || "none that can draw 3D";
  return { works: !!adapter, name, software: !!info?.isFallbackAdapter || SOFTWARE.test(name) };
}

let known: Promise<Graphics> | null = null;

export const graphics = () => (known ??= look());
