import { expect, test } from "bun:test";
import path from "node:path";
import { auditArchitecture, extractDependencies } from "../lib/architecture.ts";

const repository = path.resolve(import.meta.dir, "../..");

test("production modules obey the layered dependency contract", async () => {
  const report = await auditArchitecture(repository);
  expect(report.violations).toEqual([]);
  expect(report.cycles).toEqual([]);
  const byName = new Map(report.modules.map((module) => [module.name, module]));

  // 渲染无关模型与平台探测彼此分离：策略层不再回头依赖 Win32 浮层实现。
  expect(byName.get("presentation")?.dependencies).not.toContain("osd");
  expect(byName.get("settings")?.dependencies).not.toContain("osd");
  expect(byName.get("ui_bridge")?.dependencies).not.toContain("osd");
  expect(byName.get("osd_policy")?.dependencies).not.toContain("osd");
  expect(byName.get("osd_policy")?.dependencies).toContain("window_probe");

  // 后台采样线程通过 SamplerUi 输出端口与界面解耦，不直接依赖 UI 桥接。
  expect(byName.get("sampler")?.dependencies).not.toContain("ui_bridge");
  expect(byName.get("sampler")?.dependencies).not.toContain("native_ui");
});

test("dependency extractor understands braced imports and ignores comments", () => {
  const modules = new Set(["osd", "presentation", "settings", "osd_model"]);
  const source = `
    // use crate::osd::NativeOverlay; 注释不算依赖
    use crate::{osd, presentation::osd_frame};
    use crate::settings::SettingsStore;
    use crate::osd_model::{OsdFrame, OverlayConfig};
  `;
  expect(extractDependencies(source, modules)).toEqual([
    "osd",
    "osd_model",
    "presentation",
    "settings",
  ]);
});