import { readFile, readdir } from "node:fs/promises";
import path from "node:path";

export const SOURCE_DIR = "native-prototype/src";

/**
 * 分层依赖白名单（生产源码，不含测试专用依赖——当前测试也不破坏这些规则）。
 * `*` 仅用于组合根：main 启动装配、app 负责把 UI、编辑器和采样线程接在一起。
 */
export const ALLOWED_DEPENDENCIES: Readonly<Record<string, readonly string[] | "*">> = {
  // L0 纯模型 / 纯函数叶子层：零内部依赖，可独立测试
  osd_model: [],
  trace: [],
  window_layout: [],
  native_ui: [],
  etw_reap: [],
  launch_paths: [],
  // L1 平台与渲染边界
  window_probe: ["osd_model"],
  osd: ["osd_model"],
  // L2 领域策略 / 展示 / 设置（只依赖共享契约 hardware::types 与模型）
  presentation: ["hardware", "osd_model"],
  settings: ["hardware", "osd_model"],
  game_library: ["hardware"],
  osd_policy: ["hardware", "osd_model", "presentation", "window_probe"],
  // L3 适配器：UI 桥接与后台采集 / 编辑控制器
  ui_bridge: ["hardware", "osd_model", "presentation", "settings"],
  editor: [
    "hardware",
    "osd_model",
    "osd_policy",
    "osd",
    "presentation",
    "settings",
    "ui_bridge",
  ],
  sampler: [
    "collector",
    "hardware",
    "osd",
    "osd_model",
    "osd_policy",
    "presentation",
    "settings",
    "trace",
  ],
  collector: ["etw_reap", "hardware"],
  hardware: [],
  // L4 组合根
  app: "*",
  main: "*",
};

/** 允许直接耦合 Slint 的模块：UI 桥接、编辑控制器与组合根。 */
const SLINT_ALLOWED = new Set(["main", "app", "editor", "ui_bridge"]);
/** 允许直接调用 Win32 API 的平台模块。 */
const WIN32_ALLOWED = new Set(["collector", "etw_reap", "game_library", "native_ui", "osd", "window_probe"]);

export interface ModuleInfo {
  name: string;
  lines: number;
  dependencies: string[];
}

export interface ArchitectureReport {
  modules: ModuleInfo[];
  edges: number;
  violations: string[];
  cycles: string[][];
}

function stripComments(source: string): string {
  return source.replaceAll(/\/\*[\s\S]*?\*\//g, "").replaceAll(/\/\/[^\n]*/g, "");
}

/** 提取一个源文件对 `crate::` 内部模块的引用（含 `use crate::{...}` 花括号形式）。 */
export function extractDependencies(source: string, moduleNames: ReadonlySet<string>): string[] {
  const cleaned = stripComments(source);
  const dependencies = new Set<string>();
  for (const match of cleaned.matchAll(/\bcrate::([a-z_][a-z0-9_]*)\b/g)) {
    dependencies.add(match[1]!);
  }
  for (const match of cleaned.matchAll(/\buse\s+crate::\{([\s\S]*?)\};/g)) {
    for (const word of match[1]!.matchAll(/\b([a-z_][a-z0-9_]*)\b/g)) {
      if (moduleNames.has(word[1]!)) dependencies.add(word[1]!);
    }
  }
  dependencies.delete("self");
  return [...dependencies].sort();
}

function findCycles(graph: ReadonlyMap<string, readonly string[]>): string[][] {
  const state = new Map<string, 0 | 1 | 2>();
  const stack: string[] = [];
  const cycles: string[][] = [];
  const visit = (node: string) => {
    state.set(node, 1);
    stack.push(node);
    for (const next of graph.get(node) ?? []) {
      const nextState = state.get(next) ?? 0;
      if (nextState === 0) {
        visit(next);
      } else if (nextState === 1) {
        const start = stack.indexOf(next);
        cycles.push([...stack.slice(start), next]);
      }
    }
    stack.pop();
    state.set(node, 2);
  };
  for (const node of [...graph.keys()].sort()) {
    if ((state.get(node) ?? 0) === 0) visit(node);
  }
  return cycles;
}

export async function auditArchitecture(repository: string): Promise<ArchitectureReport> {
  const sourceDirectory = path.join(repository, SOURCE_DIR);
  const entries = await readdir(sourceDirectory, { withFileTypes: true });
  const files = entries
    .filter((entry) => entry.isFile() && entry.name.endsWith(".rs"))
    .map((entry) => entry.name)
    .sort();
  const moduleNames = new Set(
    files.filter((file) => file !== "main.rs").map((file) => file.slice(0, -3)),
  );
  const violations: string[] = [];
  const modules: ModuleInfo[] = [];
  const productionGraph = new Map<string, readonly string[]>();
  const mainSource = await readFile(path.join(sourceDirectory, "main.rs"), "utf8");

  for (const file of files) {
    const name = file.slice(0, -3);
    const source = await readFile(path.join(sourceDirectory, file), "utf8");
    const dependencies = extractDependencies(source, moduleNames);
    const lines = source.split("\n").length - (source.endsWith("\n") ? 1 : 0);
    modules.push({ name, lines, dependencies });

    const rule = ALLOWED_DEPENDENCIES[name];
    if (rule === undefined) {
      violations.push(`${file}: 未在 ALLOWED_DEPENDENCIES 中声明的模块，无法确认分层归属`);
    } else if (rule !== "*") {
      for (const dependency of dependencies) {
        if (!rule.includes(dependency) && dependency !== name) {
          violations.push(`${file}: 不允许依赖 ${dependency}（允许：${rule.join(", ") || "无"}）`);
        }
      }
      if (name !== "main" && !productionGraph.has(name)) productionGraph.set(name, dependencies);
    }

    if (/\bslint::/.test(source) && !SLINT_ALLOWED.has(name)) {
      violations.push(`${file}: 核心/平台层不得依赖 slint::`);
    }
    if (/\b(?:windows|windows_sys)::|Win32::/.test(source) && !WIN32_ALLOWED.has(name)) {
      violations.push(`${file}: 非平台模块不得直接调用 Win32 API`);
    }
    if (name !== "main" && !new RegExp(`\\bmod\\s+${name}\\s*;`).test(mainSource)) {
      violations.push(`main.rs: 未声明源文件 ${file} 对应的模块 ${name}`);
    }
  }

  for (const declared of mainSource.matchAll(/\bmod\s+([a-z_][a-z0-9_]*)\s*;/g)) {
    const name = declared[1]!;
    if (!moduleNames.has(name)) {
      violations.push(`main.rs: 声明了不存在的模块 ${name}`);
    }
  }

  const cycles = findCycles(productionGraph);
  for (const cycle of cycles) {
    violations.push(`检测到分层循环依赖：${cycle.join(" -> ")}`);
  }
  const edges = modules.reduce((total, module) => total + module.dependencies.length, 0);
  return { modules, edges, violations, cycles };
}