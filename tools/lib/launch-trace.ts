// Shared decoder for native GUI observations. It authenticates neither processes nor actions.
import path from "node:path";
import { sameCanonicalPath as samePath } from "./paths.ts";

export const MAX_TRACE_BYTES = 32 * 1024 * 1024;
type Obj = Record<string, unknown>;
export type Observation = { requested: string; canonical: string; error: null };
type Launch = {
  pid: number; recordedAtUnixMs: number;
  paths: Record<"image" | "resources" | "state" | "cwd" | "trace", Observation>;
};
export type Collector = { result: string | null; cleanupError: string | null };
export function need(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}
export function object(value: unknown, label: string): Obj {
  need(value !== null && typeof value === "object" && !Array.isArray(value), `${label}: expected object`);
  return value as Obj;
}
export function exact(value: unknown, keys: string[], label: string): Obj {
  const obj = object(value, label), actual = Object.keys(obj);
  need(actual.length === keys.length && keys.every(key => Object.hasOwn(obj, key)), `${label}: unknown or missing fields`);
  return obj;
}
export function localAbsolute(value: unknown, label: string, allowRustPrefix = false): string {
  need(typeof value === "string" && value.length > 0, `${label}: expected nonempty local absolute path`);
  let local = value;
  // Rust's real Windows canonicalization emits \\?\C:\... . Strip ONLY this
  // local-drive prefix in canonical observations; never UNC/device/request paths.
  if (allowRustPrefix && process.platform === "win32" && /^\\\\\?\\[a-z]:\\/i.test(local)) local = local.slice(4);
  need(path.isAbsolute(local) && (process.platform !== "win32" || /^[a-z]:\\/i.test(local))
    && samePath(local, path.resolve(local)), `${label}: expected canonical local absolute path`);
  const relative = local.slice(path.parse(local).root.length);
  need(!/[\\\x00-\x1f\x7f-\x9f<>:"|?*]/.test(process.platform === "win32" ? relative.replaceAll("\\", "/") : relative)
    && (process.platform !== "win32" || !relative.includes("/"))
    && !relative.split(path.sep).some(part => !part || part === "." || part === ".." || /[. ]$/.test(part)
      || /^(?:con|prn|aux|nul|conin\$|conout\$|clock\$|com[1-9¹²³]|lpt[1-9¹²³])(?: *\.|$)/i.test(part)),
  `${label}: expected canonical local absolute path`);
  return local;
}
function positiveInteger(value: unknown, label: string): number {
  need(typeof value === "number" && Number.isSafeInteger(value) && value > 0, `${label}: expected positive safe integer`);
  return value;
}
function observation(value: unknown, label: string): Observation {
  const obj = exact(value, ["requested", "canonical", "error"], label);
  need(obj.error === null, `${label}: path observation error must be null`);
  const requested = localAbsolute(obj.requested, `${label}.requested`);
  const canonical = localAbsolute(obj.canonical, `${label}.canonical`, true);
  need(samePath(requested, canonical), `${label}: requested/canonical path differs or is redirected`);
  return { requested, canonical, error: null };
}
export function parseTrace(raw: ArrayBuffer, checkSample?: (stats: Obj, label: string) => void): { launch: Launch; collector: Collector } {
  need(raw.byteLength > 0 && new Uint8Array(raw)[raw.byteLength - 1] === 10, "trace must be complete JSONL ending in newline");
  // Keep a BOM visible to JSON.parse. JSONL is UTF-8, not a BOM-tolerant wrapper.
  const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(raw);
  const lines = text.split("\n"); lines.pop();
  let phase = 0, launch: Launch | undefined, collector: Collector | undefined;
  for (const [index, line] of lines.entries()) {
    const label = `trace line ${index + 1}`;
    need(line.trim().length > 0, `${label}: empty JSONL line`);
    const event = object(JSON.parse(line), label);
    need(typeof event.event === "string", `${label}: event must be a string`);
    if (event.event === "launch-paths") {
      need(phase === 0, "launch-paths must be unique and precede collector-start");
      exact(event, ["event", "schemaVersion", "pid", "recordedAtUnixMs", "paths"], "launch-paths");
      need(event.schemaVersion === 1, "launch-paths: unsupported schemaVersion");
      const pid = positiveInteger(event.pid, "launch-paths.pid"), time = event.recordedAtUnixMs;
      need(typeof time === "number" && Number.isSafeInteger(time) && time >= 0, "recordedAtUnixMs: expected nonnegative safe integer");
      need(time <= Date.now() + 60_000, "recordedAtUnixMs is more than 60 seconds in the future (not time authentication)");
      const paths = exact(event.paths, ["image", "resources", "state", "cwd", "trace"], "launch-paths.paths");
      launch = { pid, recordedAtUnixMs: time, paths: {
        image: observation(paths.image, "paths.image"), resources: observation(paths.resources, "paths.resources"),
        state: observation(paths.state, "paths.state"), cwd: observation(paths.cwd, "paths.cwd"), trace: observation(paths.trace, "paths.trace"),
      } };
      phase = 1;
    } else if (event.event === "collector-start") {
      need(phase === 1 && launch, "collector-start must be unique and follow launch-paths");
      exact(event, ["event", "pid", "elevated", "bridge_started", "presentmon_configured", "notices"], "collector-start");
      need(positiveInteger(event.pid, "collector-start.pid") === launch.pid, "collector-start PID differs from launch-paths PID");
      need(event.elevated === true, "collector-start elevated must be true");
      need(typeof event.bridge_started === "boolean" && typeof event.presentmon_configured === "boolean"
        && Array.isArray(event.notices) && event.notices.every(notice => typeof notice === "string"), "collector-start: invalid flags or notices");
      phase = 2;
    } else if (event.event === "sample") {
      need(phase === 2, "sample must follow collector-start and precede collector-stop");
      exact(event, ["event", "stats"], "sample");
      const stats = object(event.stats, "sample.stats");
      // Path-only preflight needs no sample policy. Avoid retaining all stats in memory.
      checkSample?.(stats, `${label} sample.stats`);
    } else if (event.event === "collector-stop") {
      need(phase === 2, "collector-stop must be unique and follow collector-start");
      exact(event, ["event", "result", "cleanup_error"], "collector-stop");
      need((event.result === null || typeof event.result === "string")
        && (event.cleanup_error === null || typeof event.cleanup_error === "string"), "collector-stop: result and cleanup_error must be string or null");
      collector = { result: event.result, cleanupError: event.cleanup_error }; phase = 3;
      need(index === lines.length - 1, "collector-stop must be last");
    } else throw new Error(`${label}: unknown event ${event.event}`);
  }
  need(phase === 3 && launch && collector, "trace requires exactly one launch-paths, collector-start, and collector-stop");
  // JSON.parse semantics intentionally do not promise duplicate JSON-key detection.
  return { launch, collector };
}
