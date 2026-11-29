import { invoke } from "@tauri-apps/api/core";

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
  shape: { type: string } & Record<string, unknown>;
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
  researchSpec: (path: string) => invoke<MachineSpec>("research_spec", { path }),
  loadSpec: (path: string) => invoke<MachineSpec | null>("load_spec", { path }),
  applySpec: (path: string, machine: MachineDoc) =>
    invoke<{ machine: MachineDoc; applied: { param: string; value: number; from: string; detail: string }[] }>("apply_spec", { path, machine }),
  projectStamp: (path: string) => invoke<number>("project_stamp", { path }),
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
  machinePresets: () => invoke<{ name: string; machine: MachineDoc }[]>("machine_presets"),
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
  buildScene: (machine: MachineDoc) => invoke<BuildResult>("build_scene", { machine }),
};
