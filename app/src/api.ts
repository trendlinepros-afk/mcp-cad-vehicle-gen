import { invoke as call } from "@tauri-apps/api/core";
import { noteError } from "./errors";

/** Calls the app's core; failures are remembered for a problem report. */
const invoke = <T>(command: string, args?: Record<string, unknown>): Promise<T> =>
  call<T>(command, args).catch((e) => {
    noteError(command, e);
    throw e;
  });

export type MachineClass =
  | "excavator" | "dozer" | "loader" | "truck" | "trailer" | "wash_plant" | "crane"
  | "generator_set" | "pump_system" | "compressor" | "light_tower" | "other";

export const MACHINE_CLASSES: { value: MachineClass; label: string }[] = [
  { value: "excavator", label: "Excavator" },
  { value: "dozer", label: "Dozer" },
  { value: "loader", label: "Loader" },
  { value: "truck", label: "Truck" },
  { value: "trailer", label: "Trailer" },
  { value: "wash_plant", label: "Wash plant" },
  { value: "crane", label: "Crane" },
  { value: "generator_set", label: "Generator set" },
  { value: "pump_system", label: "Pump system" },
  { value: "compressor", label: "Compressor" },
  { value: "light_tower", label: "Light tower" },
  { value: "other", label: "Other equipment" },
];

export interface ProjectMeta {
  format_version: number;
  id: string;
  name: string;
  machine_class: MachineClass;
  make?: string | null;
  model?: string | null;
  variant?: string | null;
  created: string;
  modified: string;
}

export interface Project {
  path: string;
  meta: ProjectMeta;
}

export interface ProjectList {
  projects: Project[];
  broken: { path: string; error: string }[];
}

export interface AppInfo {
  version: string;
  projects_root: string;
  kernel: string;
}

export type Rgb = [number, number, number];

export interface ExcavatorParams {
  [key: string]: number | boolean | Rgb;
  paint: Rgb;
  undercarriage: Rgb;
  cylinder_paint: Rgb;
  bucket_paint: Rgb;
  front_guard: boolean;
}

export interface CustomPart {
  name: string;
  parent?: string | null;
  shape?: { type: string } & Record<string, unknown>;
  shapes?: { shape: { type: string } & Record<string, unknown>; material?: string }[];
  material: string;
}

export interface CustomMachine {
  materials: { name: string; color: Rgb }[];
  parts: CustomPart[];
}

export type MachineDoc =
  | { family: "excavator"; params: ExcavatorParams }
  | { family: "custom"; params: CustomMachine };

export interface SpecValue {
  key: string;
  value: number;
  unit: string;
  source_url: string;
  quote: string;
  confidence: number;
}

export interface MachineSpec {
  make: string;
  model: string;
  variant?: string | null;
  class: string;
  values: SpecValue[];
  extras: SpecValue[];
  notes: string;
  reference_images?: { image_url: string; page_url: string; view: string; caption: string }[];
}

export interface PhotoSource {
  origin: string;
  url?: string | null;
  page_url?: string | null;
  view?: string | null;
  caption?: string | null;
  added: string;
}

export interface Photo {
  name: string;
  path: string;
  bytes: number;
  source?: PhotoSource | null;
}

export interface ChatMessage {
  id: string;
  role: "user" | "assistant";
  text: string;
  pins: number[];
  /** Screenshots pasted with the message (file names in the project). */
  images?: string[];
  author: string;
  at: string;
}

export type Finish =
  | "paint" | "bare_steel" | "glass" | "rubber" | "chrome"
  | "leather" | "fabric" | "plastic" | "floor_mat" | "tread_plate" | "screen" | "cast_iron";

export interface Layers {
  chips: number;
  rust: number;
  dust: number;
  mud: number;
  fade: number;
  streaks: number;
}

export interface MaterialTexture {
  name: string;
  color?: Rgb | null;
  roughness?: number | null;
  metallic?: number | null;
  finish?: Finish | null;
  wear?: number | null;
  layers?: Layers | null;
  /** Scanned library texture, e.g. "ambientcg:Leather026" ("" = procedural only). */
  library?: string | null;
}

export interface BakeIndexEntry {
  node: number;
  node_name: string;
  surface: number;
  key: string;
  size: number;
}

export interface BakeIndex {
  scene_hash: string;
  entries: BakeIndexEntry[];
  sources: [string, string][];
  seconds: number;
}

export interface TextureCandidate {
  spec: string;
  name: string;
  category: string;
  tags: string[];
  preview_url: string;
}

export interface TextureSet {
  /** "own" (default): only the app's own patterns; "library": also downloaded scans. */
  textures?: "own" | "library";
  condition?: number | null;
  materials: MaterialTexture[];
  notes: string;
}

/** A material slot as built (linear colour). */
export interface SceneMaterial {
  name: string;
  base_color: Rgb;
  roughness: number;
  metallic: number;
  wear: number;
  finish: Finish;
  layers: Layers;
}

/** A run the app closed in the middle of (power cut, crash). */
export interface RunMarker {
  kind: "chat" | "research";
  started: string;
  updated: string;
  request: string;
  steps: string[];
}

/** A project's spec research: running in the background, or how it ended. */
export interface ResearchJob {
  path: string;
  running: boolean;
  /** Seconds since the Unix epoch. */
  started: number;
  message: string | null;
  failed: boolean;
  /** This run's spend so far and its limit (USD, list prices). */
  spent_usd: number;
  limit_usd: number;
  /** Why the run ended, e.g. "stopped at the $3.00 limit". */
  stop_reason: string | null;
}

/** Claude API spend for one project (USD, list prices). */
export interface UsageSummary {
  total_usd: number;
  requests: number;
  input_tokens: number;
  output_tokens: number;
  web_searches: number;
  by_source: Record<string, number>;
}

export interface UpdateInfo {
  current: string;
  latest: string;
  available: boolean;
  notes: string;
  url: string | null;
  size: number;
}

export type PinStatus = "open" | "planned" | "fixed" | "wont_fix";

export interface PinView {
  target: [number, number, number];
  distance: number;
  yaw: number;
  pitch: number;
}

export interface Pin {
  id: string;
  number: number;
  part: string;
  local: [number, number, number];
  world: [number, number, number];
  normal: [number, number, number];
  note: string;
  status: PinStatus;
  plan: string;
  author: string;
  view?: PinView | null;
  created: string;
  updated: string;
}

export interface PickHit {
  node: number;
  part: string;
  point: [number, number, number];
  local: [number, number, number];
  normal: [number, number, number];
}

export interface McpInfo {
  command: string | null;
  claude_desktop_config: string;
  claude_code_command: string;
  chatgpt_config: string;
}

/** One line of the connection test. */
export interface Check {
  title: string;
  state: "ok" | "info" | "warn" | "bad";
  message: string;
  fix: string | null;
}

export interface Field {
  key: string;
  label: string;
  group: string;
  min: number;
  max: number;
}

export interface FamilyInfo {
  family: string;
  fields: Field[];
}

export interface BuildResult {
  scene: string;
  kernel: string;
  worker_problem: string | null;
  textures: BakeIndex | null;
  bake_stale: boolean;
  violations: Violation[];
}

/** A broken hard build rule: clipping or an unattached piece. */
export interface Violation {
  rule: "no_clipping" | "must_attach";
  part: string;
  other: string | null;
  at: [number, number, number];
  pose: string;
  message: string;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  listProjects: () => invoke<ProjectList>("list_projects"),
  createProject: (name: string, machineClass: MachineClass, make?: string, model?: string, variant?: string) =>
    invoke<Project>("create_project", { name, machineClass, make, model, variant }),
  setIdentity: (path: string, make: string, model: string, variant: string) =>
    invoke<Project>("set_identity", { path, make, model, variant }),
  apiKeyStatus: () => invoke<boolean>("api_key_status"),
  setApiKey: (key: string) => invoke<void>("set_api_key", { key }),
  startResearch: (path: string) => invoke<ResearchJob>("start_research", { path }),
  researchStatus: (path: string) => invoke<ResearchJob | null>("research_status", { path }),
  researchBudget: (path: string) => invoke<number>("research_budget", { path }),
  setResearchBudget: (path: string, usd: number) => invoke<number>("set_research_budget", { path, usd }),
  interruptedRuns: (path: string) =>
    invoke<{ chat: RunMarker | null; research: RunMarker | null }>("interrupted_runs", { path }),
  dismissRun: (path: string, kind: "chat" | "research") => invoke<void>("dismiss_run", { path, kind }),
  chatRunning: (path: string) => invoke<boolean>("chat_running", { path }),
  runLog: (path: string) => invoke<RunMarker | null>("run_log", { path }),
  loadSpec: (path: string) => invoke<MachineSpec | null>("load_spec", { path }),
  projectStamp: (path: string) => invoke<number>("project_stamp", { path }),
  chatLimit: (path: string) => invoke<number>("chat_limit", { path }),
  setChatLimit: (path: string, usd: number) => invoke<number>("set_chat_limit", { path, usd }),
  /** Make the Claude Desktop extension and open it; returns where it is. */
  addToClaude: () => invoke<string>("add_to_claude"),
  testConnection: () => invoke<Check[]>("test_connection"),
  licenceText: (which: "own" | "third-party" | "lgpl" | "occt-exception") => invoke<string>("licence_text", { which }),
  saveProblemReport: (window: { about: string[]; errors: string[]; note: string }) =>
    invoke<{ path: string; text: string }>("save_problem_report", { window }),
  showProblemReport: () => invoke<void>("show_problem_report"),
  openDiscord: () => invoke<void>("open_discord"),
  mcpInfo: () => invoke<McpInfo>("mcp_info"),
  listPins: (path: string) => invoke<Pin[]>("list_pins", { path }),
  addPin: (
    path: string,
    pin: { part: string; local: number[]; world: number[]; normal: number[]; note: string; author: string; view?: PinView | null },
  ) => invoke<Pin>("add_pin", { path, pin }),
  updatePin: (path: string, id: string, update: { note?: string; status?: PinStatus; plan?: string }) =>
    invoke<Pin>("update_pin", { path, id, update }),
  deletePin: (path: string, id: string) => invoke<boolean>("delete_pin", { path, id }),
  renameProject: (path: string, name: string) =>
    invoke<Project>("rename_project", { path, name }),
  machineFields: () => invoke<FamilyInfo[]>("machine_fields"),
  loadMachine: (path: string) => invoke<MachineDoc | null>("load_machine", { path }),
  saveMachine: (path: string, machine: MachineDoc) => invoke<void>("save_machine", { path, machine }),
  knowledgeIndex: () => invoke<{ id: string; title: string; summary: string }[]>("knowledge_index"),
  knowledgeSearch: (query: string) =>
    invoke<{ id: string; title: string; summary: string; score: number; excerpt: string }[]>("knowledge_search", { query }),
  knowledgeArticle: (id: string) => invoke<{ id: string; title: string; summary: string; body: string; tags: string[] }>("knowledge_article", { id }),
  calcCylinder: (boreMm: number, rodMm: number, pressureMpa: number, flowLpm: number) =>
    invoke<{ push_kn: number; pull_kn: number; extend_m_s: number; retract_m_s: number; hydraulic_kw: number }>("calc_cylinder", {
      boreMm,
      rodMm,
      pressureMpa,
      flowLpm,
    }),
  buildScene: (machine: MachineDoc, path: string) => invoke<BuildResult>("build_scene", { machine, path }),
  clearMachine: (path: string) => invoke<void>("clear_machine", { path }),
  listPhotos: (path: string) => invoke<Photo[]>("list_photos", { path }),
  addPhoto: (path: string, name: string, data: string) => invoke<string>("add_photo", { path, name, data }),
  deletePhoto: (path: string, name: string) => invoke<void>("delete_photo", { path, name }),
  readPhoto: (path: string, name: string, max?: number) => invoke<string>("read_photo", { path, name, max }),
  loadChat: (path: string) => invoke<ChatMessage[]>("load_chat", { path }),
  postChat: (path: string, text: string, pins: number[], images: string[] = []) =>
    invoke<ChatMessage>("post_chat", { path, text, pins, images }),
  saveChatImage: (path: string, data: string) => invoke<string>("save_chat_image", { path, data }),
  chatImage: (path: string, name: string) => invoke<string>("chat_image", { path, name }),
  clearChat: (path: string) => invoke<void>("clear_chat", { path }),
  runChat: (path: string) => invoke<ChatMessage>("run_chat", { path }),
  loadTexture: (path: string) => invoke<TextureSet | null>("load_texture", { path }),
  saveTexture: (path: string, texture: TextureSet) => invoke<void>("save_texture", { path, texture }),
  clearTexture: (path: string) => invoke<void>("clear_texture", { path }),
  bakeTextures: (path: string) => invoke<BakeIndex>("bake_textures", { path }),
  readTextureMap: (path: string, key: string, kind: "albedo" | "normal" | "orm") =>
    invoke<ArrayBuffer>("read_texture_map", { path, key, kind }),
  searchTextures: (query: string, source?: string) => invoke<TextureCandidate[]>("search_textures", { query, source }),
  textureDefaults: () => invoke<[string, string | null][]>("texture_defaults"),
  exportGlb: (path: string) => invoke<string>("export_glb", { path }),
  /** Check (write false) or export (write true) the Dirt Digger pack; returns the report text. */
  gamePack: (path: string, write: boolean, textured = false) =>
    invoke<string>("game_pack", { path, write, textured }),
  collisionScene: (path: string) => invoke<{ scene: string; shapes: string }>("collision_scene", { path }),
  projectUsage: (path: string) => invoke<UsageSummary>("project_usage", { path }),
  checkUpdate: () => invoke<UpdateInfo>("check_update"),
  installUpdate: (url: string) => invoke<void>("install_update", { url }),
};
