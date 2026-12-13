// Read-only binding of synthetic/native launch-paths claims to independently
// extracted content. Never executes products, bridges, Git, or an evidence gate.
import { lstat, realpath } from "node:fs/promises";
import path from "node:path";
import { readFileSystemMetadata, sameFileSystemIdentity, sha256, verifyFileSystemIdentity,
  type FileSystemEntryKind, type FileSystemMetadataReader } from "./evidence.ts";
import { resolveContainedFile } from "./lib/paths.ts";
import { resolveIndependentDirectory, verifyPortable } from "./verify-portable.ts";

export const MAX_TRACE_BYTES = 32 * 1024 * 1024;
const MAX_CANDIDATE_BYTES = 8 * 1024 * 1024;
type Obj = Record<string, unknown>;
type Observation = { requested: string; canonical: string; error: null };
type Launch = {
  pid: number; recordedAtUnixMs: number;
  paths: Record<"image" | "resources" | "state" | "cwd" | "trace", Observation>;
};
type Collector = { result: string | null; cleanupError: string | null };
export type LaunchPathsResult = {
  status: "path-binding-consistent"; release: "blocked";
  candidateSha256: string; traceSha256: string; traceBytes: number;
  pid: number; recordedAtUnixMs: number;
  extractionRoot: string; stateRoot: string; workingDirectory: string;
  tracePath: string; files: number; collector: Collector;
};
function need(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}
function object(value: unknown, label: string): Obj {
  need(value !== null && typeof value === "object" && !Array.isArray(value), `${label}: expected object`);
  return value as Obj;
}
function exact(value: unknown, keys: string[], label: string): Obj {
  const obj = object(value, label), actual = Object.keys(obj);
  need(actual.length === keys.length && keys.every(key => Object.hasOwn(obj, key)), `${label}: unknown or missing fields`);
  return obj;
}
function asciiFold(value: string): string {
  return value.replace(/[A-Z]/g, character => character.toLowerCase());
}
function samePath(a: string, b: string): boolean {
  // Conservatively fold ASCII A-Z only. JavaScript Unicode lowercase is NOT an
  // NTFS equivalence rule: real Windows K and K (U+212A) can be different roots.
  // Non-ASCII canonical spelling is stricter, even on case-insensitive volumes.
  return process.platform === "win32" ? asciiFold(a) === asciiFold(b) : a === b;
}
function ancestorOrSame(a: string, b: string): boolean {
  // Both inputs are already native canonical absolute roots. Do not let
  // path.win32.relative introduce its own wider Unicode lowercase comparison.
  const prefix = a.endsWith(path.sep) ? a : `${a}${path.sep}`;
  return samePath(a, b) || samePath(b.slice(0, prefix.length), prefix);
}
function disjoint(a: string, b: string): void {
  need(!ancestorOrSame(a, b) && !ancestorOrSame(b, a), "stateRoot and extractionRoot must be mutually independent (no equality, ancestor, or descendant)");
}
function canonicalRelative(value: string, label: string): string {
  const segments = value.split("/");
  need(value.length > 0 && !path.posix.isAbsolute(value) && !path.win32.isAbsolute(value)
    && !/[\\\x00-\x1f\x7f-\x9f<>:"|?*]/.test(value)
    && !segments.some(part => !part || part === "." || part === ".." || /[. ]$/.test(part)
      || /^(?:con|prn|aux|nul|conin\$|conout\$|clock\$|com[1-9¹²³]|lpt[1-9¹²³])(?: *\.|$)/i.test(part)),
  `${label}: expected canonical forward-relative path`);
  return value;
}
function localAbsolute(value: unknown, label: string, allowRustPrefix = false): string {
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
function parseTrace(raw: ArrayBuffer): { launch: Launch; collector: Collector } {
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
      exact(event, ["event", "stats"], "sample"); object(event.stats, "sample.stats");
      // No inspection of hardware truth, ETW, game actions, or sample plausibility.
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
type Stamp = { dev: string; ino: string; birthtimeNs: string; size?: string; mtimeNs?: string; ctimeNs?: string };
/** Internal decimal strings retain bigint precision and remain JSON-safe.
 * Nanosecond fields do not imply nanosecond filesystem timestamp resolution.
 */
export function launchPathStamp(info: unknown, file = false): Stamp {
  const { dev, ino, birthtimeNs, size, mtimeNs, ctimeNs } = object(info, "filesystem stamp");
  need(typeof dev === "bigint" && dev > 0n, "filesystem stamp: dev must be a positive bigint");
  need(typeof ino === "bigint" && ino > 0n, "filesystem stamp: ino must be a positive bigint");
  need(typeof birthtimeNs === "bigint" && birthtimeNs >= 0n, "filesystem stamp: birthtimeNs must be a nonnegative bigint");
  if (file) {
    need(typeof size === "bigint" && size >= 0n, "filesystem stamp: size must be a nonnegative bigint");
    // Negative epoch timestamps can be legitimate; their exact bigint type matters.
    need(typeof mtimeNs === "bigint", "filesystem stamp: mtimeNs must be a bigint");
    need(typeof ctimeNs === "bigint", "filesystem stamp: ctimeNs must be a bigint");
  }
  return { dev: String(dev), ino: String(ino), birthtimeNs: String(birthtimeNs),
    ...(file ? { size: String(size), mtimeNs: String(mtimeNs), ctimeNs: String(ctimeNs) } : {}) };
}
function unchanged(a: Stamp, b: Stamp, label: string): void {
  need(JSON.stringify(a) === JSON.stringify(b), `${label} replaced or changed during verification`);
}
async function directory(repository: string, root: string): Promise<{ root: string; stamp: Stamp }> {
  localAbsolute(root, "directoryRoot");
  const canonical = await resolveIndependentDirectory(repository, root);
  need(samePath(canonical, root), "directoryRoot canonical Unicode spelling differs from requested root");
  return { root: canonical, stamp: launchPathStamp(await lstat(canonical, { bigint: true })) };
}
async function checkedFile(root: string, relative: string, label: string, maximum: number): Promise<{ file: string; stamp: Stamp }> {
  const file = await resolveContainedFile(root, relative), lexical = path.join(root, ...relative.split("/"));
  need(samePath(file, lexical), `${label} path is redirected or noncanonical`);
  const info = await lstat(file, { bigint: true });
  need(info.isFile() && !info.isSymbolicLink() && info.nlink === 1n, `${label} must be a single-linked regular file`);
  need(info.size <= BigInt(maximum), `${label} exceeds ${maximum === MAX_TRACE_BYTES ? "32 MiB (MAX_TRACE_BYTES=33554432); no truncation" : "8 MiB"}`);
  for (let current = path.dirname(lexical); ; current = path.dirname(current)) {
    const parent = await lstat(current);
    need(parent.isDirectory() && !parent.isSymbolicLink() && samePath(await realpath(current), current), `${label} ancestor is redirected or non-directory`);
    if (samePath(current, root)) break;
    need(path.dirname(current) !== current, `${label} ancestor escaped root`);
  }
  return { file, stamp: launchPathStamp(info, true) };
}
async function readFile(root: string, relative: string, label: string, maximum: number) {
  const before = await checkedFile(root, relative, label, maximum);
  const raw = await Bun.file(before.file).arrayBuffer();
  need(raw.byteLength <= maximum, `${label} exceeds ${maximum === MAX_TRACE_BYTES ? "32 MiB (MAX_TRACE_BYTES=33554432); no truncation" : "8 MiB"}`);
  const after = await checkedFile(root, relative, label, maximum);
  need(samePath(before.file, after.file), `${label} path changed during verification`);
  unchanged(before.stamp, after.stamp, label);
  need(BigInt(raw.byteLength) === BigInt(after.stamp.size!), `${label} byte count changed during verification`);
  return { ...after, raw, sha256: sha256(raw) };
}
function bind(observed: Observation, expected: string, label: string): void {
  need(samePath(observed.requested, expected) && samePath(observed.canonical, expected), `${label} does not match the independently specified path`);
}
async function bindRuntimePath(observed: Observation, expected: string, kind: FileSystemEntryKind,
  label: string, readMetadata: FileSystemMetadataReader) {
  bind(observed, expected, label);
  // Independent lstat of the canonical observation AND the caller/candidate path.
  // ASCII path equality alone cannot establish physical filesystem identity.
  return verifyFileSystemIdentity(observed.canonical, expected, kind, label, readMetadata);
}

/** Path/content consistency ONLY. Claims do not authenticate a process, loaded
 * bytes/modules/actions, state isolation, cleanup, frozen time, or policy2 evidence.
 * Repeated snapshots detect accidental drift, not hostile concurrent mutation or
 * every possible reparse point; this tool is not a filesystem/process sandbox.
 */
export async function verifyLaunchPaths(repositoryRoot: string, candidatePath: string, extractionRoot: string, stateRoot: string, traceRelativePath: string,
  readMetadata: FileSystemMetadataReader = readFileSystemMetadata): Promise<LaunchPathsResult> {
  canonicalRelative(traceRelativePath, "traceRelativePath");
  canonicalRelative(candidatePath, "candidatePath");
  const firstExtraction = await directory(repositoryRoot, extractionRoot), firstState = await directory(repositoryRoot, stateRoot);
  disjoint(firstExtraction.root, firstState.root);
  const repository = await realpath(repositoryRoot), repositoryStamp = launchPathStamp(await lstat(repository, { bigint: true }));
  const initialCandidate = await checkedFile(repository, candidatePath, "candidate", MAX_CANDIDATE_BYTES);
  const firstPortable = await verifyPortable(repositoryRoot, candidatePath, extractionRoot);
  // Read app layout only AFTER existing independent-payload verification; bind the
  // exact candidate bytes back to its verified hash before using the app basename.
  const firstCandidate = await readFile(repository, candidatePath, "candidate", MAX_CANDIDATE_BYTES);
  need(firstCandidate.sha256 === firstPortable.candidateSha256, "candidate changed after portable verification");
  unchanged(initialCandidate.stamp, firstCandidate.stamp, "candidate");
  const candidate = object(JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(firstCandidate.raw)), "candidate");
  need(Array.isArray(candidate.payload), "candidate payload changed");
  const app = candidate.payload.map(value => object(value, "payload entry")).find(value => value.role === "app");
  need(app && typeof app.path === "string", "candidate app layout missing");
  const image = path.join(firstExtraction.root, path.posix.basename(app.path));
  const firstTrace = await readFile(firstState.root, traceRelativePath, "trace", MAX_TRACE_BYTES);
  const { launch, collector } = parseTrace(firstTrace.raw);
  const firstImageIdentity = await bindRuntimePath(launch.paths.image, image, "file", "image", readMetadata);
  const firstResourceIdentity = await bindRuntimePath(launch.paths.resources, firstExtraction.root, "directory", "resources", readMetadata);
  bind(launch.paths.state, firstState.root, "state"); bind(launch.paths.trace, firstTrace.file, "trace");
  // cwd comes exclusively from this observation, NOT the verifier/caller cwd.
  const firstCwd = await directory(repositoryRoot, launch.paths.cwd.canonical);
  bind(launch.paths.cwd, firstCwd.root, "cwd");
  const secondPortable = await verifyPortable(repositoryRoot, candidatePath, extractionRoot);
  need(secondPortable.candidateSha256 === firstPortable.candidateSha256 && secondPortable.files === firstPortable.files
    && samePath(secondPortable.extractionRoot, firstPortable.extractionRoot), "portable candidate hash, roots, or file count changed during verification");
  const secondCandidate = await readFile(repository, candidatePath, "candidate", MAX_CANDIDATE_BYTES);
  need(secondCandidate.sha256 === firstCandidate.sha256, "candidate changed during verification");
  unchanged(firstCandidate.stamp, secondCandidate.stamp, "candidate");
  const secondTrace = await readFile(firstState.root, traceRelativePath, "trace", MAX_TRACE_BYTES);
  need(secondTrace.sha256 === firstTrace.sha256 && secondTrace.raw.byteLength === firstTrace.raw.byteLength,
    "trace raw SHA-256 or bytes changed during verification");
  unchanged(firstTrace.stamp, secondTrace.stamp, "trace");
  const secondExtraction = await directory(repositoryRoot, extractionRoot), secondState = await directory(repositoryRoot, stateRoot);
  const secondCwd = await directory(repositoryRoot, launch.paths.cwd.canonical);
  disjoint(secondExtraction.root, secondState.root);
  for (const [before, after, label] of [[firstExtraction, secondExtraction, "extractionRoot"], [firstState, secondState, "stateRoot"], [firstCwd, secondCwd, "cwd"]] as const) {
    need(samePath(before.root, after.root), `${label} canonical path changed during verification`);
    unchanged(before.stamp, after.stamp, label);
  }
  bind(launch.paths.trace, secondTrace.file, "trace");
  need(samePath(await realpath(repositoryRoot), repository), "repositoryRoot canonical path changed during verification");
  unchanged(repositoryStamp, launchPathStamp(await lstat(repository, { bigint: true })), "repositoryRoot");
  const finalImageIdentity = await bindRuntimePath(launch.paths.image, path.join(secondExtraction.root, path.posix.basename(app.path)), "file", "image", readMetadata);
  const finalResourceIdentity = await bindRuntimePath(launch.paths.resources, secondExtraction.root, "directory", "resources", readMetadata);
  need(sameFileSystemIdentity(firstImageIdentity, finalImageIdentity, "file"), "image filesystem identity changed during verification");
  need(sameFileSystemIdentity(firstResourceIdentity, finalResourceIdentity, "directory"), "resources filesystem identity changed during verification");
  return { status: "path-binding-consistent", release: "blocked", candidateSha256: firstPortable.candidateSha256,
    traceSha256: firstTrace.sha256, traceBytes: firstTrace.raw.byteLength, pid: launch.pid, recordedAtUnixMs: launch.recordedAtUnixMs,
    extractionRoot: secondExtraction.root, stateRoot: secondState.root, workingDirectory: secondCwd.root,
    tracePath: secondTrace.file, files: firstPortable.files, collector };
}
if (import.meta.main) {
  try {
    const [repository, candidate, extraction, state, trace, ...extra] = Bun.argv.slice(2);
    need(repository && candidate && extraction && state && trace && extra.length === 0,
      "usage: bun tools/verify-launch-paths.ts ABSOLUTE_REPO_ROOT RELATIVE_CANDIDATE_JSON ABSOLUTE_EXTRACTED_ROOT ABSOLUTE_STATE_ROOT FORWARD_RELATIVE_TRACE_JSONL");
    console.log(JSON.stringify(await verifyLaunchPaths(repository, candidate, extraction, state, trace)));
  } catch (error) {
    console.error(JSON.stringify({ status: "blocked", release: "blocked", reason: error instanceof Error ? error.message : String(error) }));
    process.exitCode = 1;
  }
}
