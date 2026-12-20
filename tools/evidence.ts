// Read-only evidence binding gate. It never runs tests or manufactures a passed result.
import { dirname, isAbsolute, join, resolve, posix, sep } from "node:path";
import { realpath, readdir, lstat } from "node:fs/promises";
import { resolveContainedFile, sameCanonicalPath } from "./lib/paths.ts";
import { MAX_TRACE_BYTES, exact, localAbsolute, parseTrace } from "./lib/launch-trace.ts";
import { validateNet10BridgePayload } from "./lib/net10-bridge.ts";

export const REQUIRED_CASES = [
  "bridge-source-provenance", "distribution-licenses", "locked-build-tests",
  "embedded-admin-dpi-version", "hardware-live-and-missing", "settings-roundtrip",
  "future-settings-readonly", "theme-three-modes", "inline-chips-layout",
  "tray-hide-exit", "osd-no-input", "fps-target-switch-expiry", "fg-semantics",
  "dpi-scaling", "mixed-dpi-cross-screen", "portable-isolation", "shutdown-cleanup",
] as const;
const REQUIRED_STATE_FILES = new Map([
  ["settings-roundtrip", "settings.json"],
  ["theme-three-modes", "ui-preferences.json"],
]);
const REQUIRED_INPUTS = [
  "native-prototype/Cargo.toml", "native-prototype/Cargo.lock", "native-prototype/build.rs",
  "native-prototype/build-support.rs", "native-prototype/windows_resources.rs",
  "native-prototype/resource_root_check.rs", "native/app/lhm-bridge/Program.cs",
  "native/app/lhm-bridge/lhm-bridge.csproj", "native/app/lhm-bridge/packages.lock.json",
  "native-prototype/licenses/bridge-materials/SOURCES.json",
  "native-prototype/licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt",
  "package.json", "bun.lock", "tools/evidence.ts", "tools/verify-assets.ts", "tools/lib/paths.ts", "tools/lib/launch-trace.ts",
] as const;
export const REQUIRED_PAYLOAD_FILES = [
  "NOTICE.md", "licenses/NanoStat-MIT.txt", "licenses/NanoStat-MITNC-1.0.txt",
  "licenses/Slint-Royalty-free-2.0.md",
  "licenses/Lucide-LICENSE.txt", "licenses/Noto-Sans-SC-OFL.txt", "licenses/MPL-2.0.txt",
  "licenses/Apache-2.0.txt", "licenses/THIRD-PARTY-RUST.md",
  "licenses/OFL-1.1.txt", "licenses/FONT-ATTRIBUTION.txt",
  "licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt",
  "licenses/net10-dependencies/originals/BlackSharp-MPL.txt",
  "licenses/net10-dependencies/originals/DiskInfoToolkit-NOTICES.txt",
  "licenses/net10-dependencies/originals/DiskInfoToolkit-RAMSPDToolkit-MPL.txt",
  "licenses/net10-dependencies/originals/dotnet-MIT.txt",
  "licenses/net10-dependencies/originals/dotnet-NOTICES.txt",
  "licenses/net10-dependencies/originals/Info-ZIP-UnZip-5.50-LICENSE.txt",
  "licenses/net10-dependencies/originals/LibreHardwareMonitor-MPL.txt",
  "licenses/net10-dependencies/originals/LibreHardwareMonitor-NOTICES.txt",
  "licenses/net10-dependencies/originals/Mono-PATENTS-at-5.8.0.127.txt",
  "licenses/net10-dependencies/originals/Mono-Repository-LICENSE-at-5.8.0.127.txt",
  "licenses/net10-dependencies/originals/runtime-MIT.txt",
  "licenses/net10-dependencies/originals/runtime-NOTICES.txt",
  "licenses/net10-dependencies/Database-BSD-3-Clause-NOTICE.txt",
  "licenses/net10-dependencies/OWNER-REVIEW-DECISIONS.json",
  "tools/PresentMon-LICENSE.txt", "tools/PresentMon-THIRD-PARTY.txt",
] as const;
const TOOL_KEYS = ["rustc", "cargo", "bun", "dotnet", "powershell", "windowsSdk"] as const;
const MAX_SNAPSHOT_BYTES = 256 * 1024;
type Obj = Record<string, unknown>;
export type FileIdentity = { path: string; sha256: string; bytes: number };
type Payload = FileIdentity & { role: string };
type SnapshotStamp = { dev: string; ino: string; birthtimeNs: string };
type PrelaunchSnapshot = {
  startedAt: number; finishedAt: number;
  extractionRoot: string; stateRoot: string; workingDirectory: string;
  directories: { extraction: SnapshotStamp; state: SnapshotStamp; cwd: SnapshotStamp };
};
export type Binding = {
  policyVersion: 2 | 3;
  frozenAt: number;
  revision: string;
  files: FileIdentity[];
  inputs: FileIdentity[];
  artifacts: FileIdentity[];
  payload: Payload[];
  app: Payload;
  image: string;
  resourceRoot: string;
  stateDir: string;
  primary: { pid: number; startedAt: number; completedAt: number; trace: FileIdentity };
  bunVersion: string;
  runId: string;
  copyRoot?: string;
  snapshot?: FileIdentity;
};
function need(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}
function obj(value: unknown, label: string): Obj {
  need(value !== null && typeof value === "object" && !Array.isArray(value), `${label}: expected object`);
  return value as Obj;
}
function text(value: unknown, label: string): string {
  need(typeof value === "string" && value.trim().length > 0, `${label}: expected nonempty string`);
  return value;
}
function array(value: unknown, label: string): unknown[] {
  need(Array.isArray(value) && value.length > 0, `${label}: expected nonempty array`);
  return value;
}
function digest(value: unknown, label: string): string {
  const result = text(value, label).toLowerCase();
  need(/^[a-f0-9]{64}$/.test(result), `${label}: expected SHA-256`);
  return result;
}
function integer(value: unknown, label: string, minimum = 1): number {
  need(typeof value === "number" && Number.isSafeInteger(value) && value >= minimum, `${label}: invalid integer`);
  return value;
}
function relativePath(value: unknown, label: string): string {
  const result = text(value, label);
  need(!isAbsolute(result) && !/[\\:]/.test(result) && !result.split("/").some(x => !x || x === "." || x === ".."), `${label}: unsafe relative path`);
  return result;
}
function files(value: unknown, label: string): FileIdentity[] {
  const seen = new Set<string>();
  return array(value, label).map((entry, index) => {
    const item = obj(entry, `${label}[${index}]`);
    const path = relativePath(item.path, `${label}.path`);
    const key = path.toLowerCase();
    need(!seen.has(key), `${label}: duplicate path ${path}`);
    seen.add(key);
    return { path, sha256: digest(item.sha256, `${label}.sha256`), bytes: integer(item.bytes, `${label}.bytes`) };
  });
}
function timestamp(value: unknown, label: string): number {
  const stamp = text(value, label);
  need(/^\d{4}-\d\d-\d\dT.+(?:Z|[+-]\d\d:\d\d)$/.test(stamp), `${label}: timezone required`);
  const parsed = Date.parse(stamp);
  need(Number.isFinite(parsed), `${label}: invalid timestamp`);
  return parsed;
}
function relatedPath(a: string, b: string): boolean {
  const prefix = a.endsWith(sep) ? a : `${a}${sep}`;
  return sameCanonicalPath(a, b) || sameCanonicalPath(b.slice(0, prefix.length), prefix);
}
function snapshotTimestamp(value: unknown, label: string): number {
  need(typeof value === "string" && Number.isFinite(Date.parse(value)) && new Date(value).toISOString() === value,
    `snapshot ${label}: expected ISO UTC timestamp with milliseconds`);
  return Date.parse(value);
}
function snapshotStamp(value: unknown, label: string): SnapshotStamp {
  const item = exact(value, ["dev", "ino", "birthtimeNs"], label);
  for (const key of ["dev", "ino", "birthtimeNs"] as const) {
    need(typeof item[key] === "string" && /^(?:0|[1-9]\d*)$/.test(item[key] as string),
      `${label}.${key}: expected canonical nonnegative decimal string`);
  }
  const dev = BigInt(item.dev as string), ino = BigInt(item.ino as string), birthtime = BigInt(item.birthtimeNs as string);
  need(dev > 0n && ino > 0n && birthtime >= 0n, `${label}: invalid filesystem identity`);
  return { dev: String(dev), ino: String(ino), birthtimeNs: String(birthtime) };
}
function sameStamp(saved: SnapshotStamp, live: SnapshotStamp): boolean {
  return saved.dev === live.dev && saved.ino === live.ino && saved.birthtimeNs === live.birthtimeNs;
}
/** Compact prelaunch-snapshot decoder shared by policy 3 only; never derives paths from the snapshot. */
function parsePrelaunchSnapshot(raw: ArrayBuffer, candidateSha256: string, files: number): PrelaunchSnapshot {
  const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(raw);
  const record = exact(JSON.parse(text), ["status", "release", "startedAt", "finishedAt", "candidateSha256", "files",
    "extractionRoot", "stateRoot", "workingDirectory", "stateEntries", "workingDirectoryEntries", "directories"], "snapshot");
  // Accept only the compact prelaunch CLI output, not pretty-printed or ambiguous duplicates.
  const compact = JSON.stringify(record);
  need(text === compact || text === compact + "\n" || text === compact + "\r\n", "expected a single compact snapshot");
  need(record.status === "prelaunch-snapshot" && record.release === "blocked", "invalid prelaunch snapshot status");
  need(record.stateEntries === 0 && record.workingDirectoryEntries === 0, "snapshot must report empty state and cwd");
  need(record.candidateSha256 === candidateSha256, "snapshot candidate SHA-256 mismatch");
  need(record.files === files, "snapshot file count mismatch");
  const startedAt = snapshotTimestamp(record.startedAt, "startedAt"), finishedAt = snapshotTimestamp(record.finishedAt, "finishedAt");
  need(startedAt <= finishedAt && finishedAt <= Date.now(), "invalid snapshot time order");
  const extractionRoot = localAbsolute(record.extractionRoot, "snapshot extractionRoot");
  const stateRoot = localAbsolute(record.stateRoot, "snapshot stateRoot");
  const workingDirectory = localAbsolute(record.workingDirectory, "snapshot workingDirectory");
  for (const [a, b, label] of [
    [extractionRoot, stateRoot, "extractionRoot and stateRoot"],
    [extractionRoot, workingDirectory, "extractionRoot and workingDirectory"],
    [stateRoot, workingDirectory, "stateRoot and workingDirectory"],
  ] as const) {
    need(!relatedPath(a, b) && !relatedPath(b, a), `snapshot ${label} must be mutually independent`);
  }
  const rawDirectories = exact(record.directories, ["extraction", "state", "cwd"], "snapshot directories");
  const directories = {
    extraction: snapshotStamp(rawDirectories.extraction, "snapshot extraction directory"),
    state: snapshotStamp(rawDirectories.state, "snapshot state directory"),
    cwd: snapshotStamp(rawDirectories.cwd, "snapshot cwd directory"),
  };
  need(new Set([directories.extraction, directories.state, directories.cwd].map(stamp => `${stamp.dev}:${stamp.ino}`)).size === 3,
    "snapshot directories must have distinct filesystem identities");
  return { startedAt, finishedAt, extractionRoot, stateRoot, workingDirectory, directories };
}

/** Known Windows payload names only. Not a substitute for observing loaded modules and child processes. */
export function checkPayloadRuntimeNames(relative: string): void {
  for (const part of relative.split("/")) {
    const name = part.toLowerCase();
    need(!["node_modules", "node.exe", "node.dll", "libnode.dll", "bun.exe", "bunx.exe"].includes(name),
      `development runtime in payload: ${relative}`);
    need(!["webview2loader.dll", "msedgewebview2.exe", "embeddedbrowserwebview.dll", "microsoftedgewebview2setup.exe"].includes(name)
      && !/^microsoft\.web\.webview2(?:\.[a-z0-9_-]+)*\.dll$/.test(name)
      && !/^microsoftedgewebview2runtimeinstaller(?:x64|x86|arm64)?\.exe$/.test(name),
    `WebView2 runtime in payload: ${relative}`);
  }
}

/** Structural binding against the pinned inventory; fixtures are never evidence of a real run. */
export function validateBinding(candidateValue: unknown, reportValue: unknown, candidateHash: string): Binding {
  const candidate = obj(candidateValue, "candidate"), report = obj(reportValue, "report");
  need(candidate.schemaVersion === 1 && report.schemaVersion === 1, "unsupported schemaVersion");
  need(candidate.policyVersion === 2 || candidate.policyVersion === 3, "unsupported policyVersion");
  need(report.policyVersion === candidate.policyVersion, "candidate and report policyVersion differ");
  const policyVersion = candidate.policyVersion as 2 | 3;
  need(digest(report.candidateSha256, "candidateSha256") === digest(candidateHash, "actual candidate hash"), "candidate hash mismatch: stale or different payload");
  const source = obj(candidate.source, "source");
  const revision = text(source.revision, "source.revision");
  need(/^[a-f0-9]{40}$/.test(revision) && source.clean === true, "candidate must name a clean Git revision");
  const inputs = files(source.inputs, "source.inputs");
  for (const required of REQUIRED_INPUTS) need(inputs.some(file => file.path === required), `missing required input ${required}`);
  const payload = files(candidate.payload, "payload").map((file, index): Payload => ({
    ...file, role: text(obj((candidate.payload as unknown[])[index], "payload").role, "payload.role"),
  }));
  for (const role of ["app", "bridge", "presentmon"]) need(payload.filter(file => file.role === role).length === 1, `payload requires exactly one ${role}`);
  const app = payload.find(file => file.role === "app")!;
  const assembled = posix.dirname(app.path);
  need(assembled !== "." && app.path.endsWith(".exe"), "app must be an EXE in a dedicated assembled directory");
  for (const [role, suffix] of [["bridge", "lhm-bridge.exe"], ["presentmon", "tools/PresentMon-2.6.0-x64.exe"]]) {
    need(payload.find(file => file.role === role)!.path === `${assembled}/${suffix}`, `wrong runtime layout for ${role}`);
  }
  for (const file of payload) {
    need(file.path.startsWith(`${assembled}/`), `payload outside assembled directory: ${file.path}`);
    checkPayloadRuntimeNames(file.path);
  }
  for (const suffix of REQUIRED_PAYLOAD_FILES) need(payload.some(file => file.path === `${assembled}/${suffix}`), `missing required payload file ${suffix}`);
  validateNet10BridgePayload(assembled, payload, inputs);
  const tools = obj(candidate.tools, "candidate.tools"), usedTools = obj(report.tools, "report.tools");
  for (const key of TOOL_KEYS) need(text(tools[key], key) === text(usedTools[key], key), `tool version mismatch: ${key}`);
  const observed = files(report.observedPayload, "observedPayload");
  need(observed.length === payload.length, "observed payload count mismatch");
  for (const file of payload) need(observed.some(actual => actual.path === file.path && actual.sha256 === file.sha256 && actual.bytes === file.bytes), `observed payload mismatch: ${file.path}`);
  const frozenAt = timestamp(candidate.frozenAt, "frozenAt"), startedAt = timestamp(report.startedAt, "startedAt"), completedAt = timestamp(report.completedAt, "completedAt");
  need(frozenAt <= startedAt && startedAt <= completedAt, "evidence predates frozen candidate or run ends before start");
  need(completedAt <= Date.now() + 60_000, "evidence timestamp is in the future");
  const runId = text(report.runId, "runId");
  need(/^[a-zA-Z0-9][a-zA-Z0-9_-]{7,100}$/.test(runId), "invalid runId");
  const launch = obj(report.launch, "launch");
  const pid = integer(launch.pid, "launch.pid");
  need(launch.elevated === true, "administrator launch not verified");
  const image = text(launch.image, "launch.image"), resourceRoot = text(launch.resourceRoot, "launch.resourceRoot"), stateDir = relativePath(launch.stateDir, "launch.stateDir");
  need(isAbsolute(image) && isAbsolute(resourceRoot), "launch paths must be absolute");
  need(stateDir.startsWith(`native-prototype/.runtime/${runId}/`) && stateDir.endsWith("/state"), "state directory must be isolated under this run-id");
  let copyRoot: string | undefined, snapshot: FileIdentity | undefined;
  if (policyVersion === 3) {
    // Policy 3 is external-copy only: report.launch.image/resourceRoot must name
    // a directory outside the repository that is verified as the frozen payload.
    const externalLaunch = exact(launch, ["pid", "elevated", "image", "resourceRoot", "stateDir", "tracePath", "copyRoot"], "launch");
    copyRoot = localAbsolute(externalLaunch.copyRoot, "launch.copyRoot");
    need(sameCanonicalPath(resourceRoot, copyRoot), "launch.resourceRoot must equal launch.copyRoot");
    need(sameCanonicalPath(image, join(copyRoot, posix.basename(app.path))), "launch.image must be the candidate app name under launch.copyRoot");
    const copyBinding = exact(report.copyBinding, ["snapshot"], "copyBinding");
    const saved = exact(copyBinding.snapshot, ["path", "sha256", "bytes"], "copyBinding.snapshot");
    snapshot = { path: relativePath(saved.path, "copyBinding.snapshot.path"), sha256: digest(saved.sha256, "copyBinding.snapshot.sha256"), bytes: integer(saved.bytes, "copyBinding.snapshot.bytes") };
    need(snapshot.bytes <= MAX_SNAPSHOT_BYTES, "copyBinding.snapshot exceeds 256 KiB");
    need(snapshot.path.startsWith(`native-prototype/.runtime/${runId}/`), "copyBinding.snapshot must be an artifact under this run-id");
  }
  // The run root must be new at launch; it cannot already contain the frozen app.
  // Conversely, state and logs must never be written into the payload.
  const overlaps = (a: string, b: string) => {
    const x = a.toLowerCase(), y = b.toLowerCase();
    return x === y || x.startsWith(`${y}/`) || y.startsWith(`${x}/`);
  };
  need(!overlaps(`native-prototype/.runtime/${runId}`, assembled), "run/state directory must be separate from the assembled payload");
  const env = obj(report.environment, "environment");
  text(env.os, "environment.os"); text(env.osBuild, "environment.osBuild");
  integer(env.sessionId, "environment.sessionId", 0);
  for (const gpu of array(env.gpus, "environment.gpus")) text(gpu, "GPU");
  for (const game of array(env.games, "environment.games")) text(game, "game");
  const displays = array(env.displays, "environment.displays").map(value => {
    const display = obj(value, "display"); text(display.id, "display.id");
    for (const key of ["width", "height", "dpiX", "dpiY"]) integer(display[key], `display.${key}`);
    return display;
  });
  need(displays.length >= 2 && new Set(displays.map(d => `${d.dpiX}/${d.dpiY}`)).size >= 2, "mixed-DPI required case has no mixed-DPI environment");
  const artifacts: FileIdentity[] = [], seenCases = new Set<string>();
  const tracePath = relativePath(launch.tracePath, "launch.tracePath");
  for (const name of REQUIRED_STATE_FILES.values()) {
    need(tracePath.toLowerCase() !== `${stateDir}/${name}`.toLowerCase(), "launch.tracePath cannot replace a required state file");
  }
  let trace: FileIdentity | undefined;
  for (const value of array(report.cases, "cases")) {
    const result = obj(value, "case"), id = text(result.id, "case.id");
    need((REQUIRED_CASES as readonly string[]).includes(id) && !seenCases.has(id), `unknown or duplicate case ${id}`);
    seenCases.add(id);
    need(["passed", "failed", "blocked", "skipped"].includes(String(result.status)), `invalid case status ${id}`);
    text(result.notes, `case ${id} notes`);
    need(result.status === "passed", `required case ${id} is ${result.status}; release blocked`);
    const evidence = files(result.artifacts, `case ${id} artifacts`);
    for (const artifact of evidence) need(artifact.path.startsWith(`native-prototype/.runtime/${runId}/`), `artifact outside this run-id: ${artifact.path}`);
    if (id === "shutdown-cleanup") trace = evidence.find(file => file.path === tracePath);
    if (id === "hardware-live-and-missing") {
      need(evidence.some(file => file.path === tracePath), `case ${id} requires launch.tracePath: ${tracePath}`);
    }
    const stateFile = REQUIRED_STATE_FILES.get(id);
    if (stateFile) {
      const required = `${stateDir}/${stateFile}`;
      need(evidence.some(file => file.path === required), `case ${id} requires ${required}`);
    }
    artifacts.push(...evidence);
  }
  for (const id of REQUIRED_CASES) need(seenCases.has(id), `missing required case ${id}`);
  need(trace, `case shutdown-cleanup requires launch.tracePath: ${tracePath}`);
  need(trace.bytes <= MAX_TRACE_BYTES, "primary trace exceeds 32 MiB");
  const cleanup = obj(report.cleanup, "cleanup");
  for (const key of ["appExited", "bridgeExited", "presentmonExited", "etwQuerySucceeded", "etwQueryComplete"]) need(cleanup[key] === true, `cleanup unconfirmed: ${key}`);
  for (const key of ["remainingOwnedEtw", "unknownOwnedEtw", "cleanupErrors"]) need(Array.isArray(cleanup[key]) && cleanup[key].length === 0, `owned ETW cleanup unconfirmed: ${key}`);
  const allFiles = [...inputs, ...payload, ...artifacts, ...(snapshot ? [snapshot] : [])], unique = new Map<string, FileIdentity>();
  for (const file of allFiles) {
    const prior = unique.get(file.path.toLowerCase());
    need(!prior || (prior.path === file.path && prior.sha256 === file.sha256 && prior.bytes === file.bytes), `conflicting file identity ${file.path}`);
    unique.set(file.path.toLowerCase(), file);
  }
  return { policyVersion, frozenAt, revision, files: [...unique.values()], inputs, artifacts, payload, app, image, resourceRoot, stateDir,
    primary: { pid, startedAt, completedAt, trace }, bunVersion: text(tools.bun, "bun"), runId,
    ...(copyRoot !== undefined ? { copyRoot, snapshot: snapshot! } : {}) };
}

export function sha256(bytes: ArrayBuffer): string {
  return new Bun.CryptoHasher("sha256").update(bytes).digest("hex");
}
async function readIdentity(root: string, entry: FileIdentity): Promise<ArrayBuffer> {
  const path = await resolveContainedFile(root, entry.path);
  need((await lstat(path)).size === entry.bytes, `file changed: ${entry.path}`);
  const bytes = await Bun.file(path).arrayBuffer();
  need(bytes.byteLength === entry.bytes && sha256(bytes) === entry.sha256.toLowerCase(), `file changed: ${entry.path}`);
  return bytes;
}
export async function verifyIdentities(root: string, identities: FileIdentity[]): Promise<void> {
  for (const entry of identities) await readIdentity(root, entry);
}
function git(root: string, args: string[]): string {
  const result = Bun.spawnSync(["git", "--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false", "-C", root, ...args], { stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: 15_000 });
  need(result.exitCode === 0 && !result.exitedDueToTimeout, `git check failed: ${result.stderr?.toString() ?? "unknown"}`);
  return result.stdout!.toString().trim();
}
/** Exact lstat identity, not a PID/module/loaded-byte authentication claim. */
export type FileSystemEntryKind = "file" | "directory";
export type FileSystemMetadata = {
  dev: bigint; ino: bigint; kind: FileSystemEntryKind | "symlink" | "other";
  birthtimeNs?: bigint;
};
export type FileSystemMetadataReader = (path: string) => Promise<FileSystemMetadata>;

/** Fail closed on unknown/zero/lossy identity or a nonmatching entry type.
 * birthtimeNs is only an additional generation signal; platform precision varies.
 * No Number coercion or JSON serialization of the bigint fields is involved.
 */
export function sameFileSystemIdentity(observed: unknown, expected: unknown, kind: FileSystemEntryKind): boolean {
  const valid = (value: unknown): value is FileSystemMetadata => {
    if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
    const entry = value as Record<string, unknown>;
    return entry.kind === kind && typeof entry.dev === "bigint" && entry.dev > 0n
      && typeof entry.ino === "bigint" && entry.ino > 0n
      && (entry.birthtimeNs === undefined || (typeof entry.birthtimeNs === "bigint" && entry.birthtimeNs >= 0n));
  };
  return valid(observed) && valid(expected) && observed.dev === expected.dev && observed.ino === expected.ino
    && observed.birthtimeNs === expected.birthtimeNs;
}

export async function readFileSystemMetadata(path: string): Promise<FileSystemMetadata> {
  const info = await lstat(path, { bigint: true });
  return { dev: info.dev, ino: info.ino,
    kind: info.isSymbolicLink() ? "symlink" : info.isFile() ? "file" : info.isDirectory() ? "directory" : "other",
    ...(info.birthtimeNs === undefined ? {} : { birthtimeNs: info.birthtimeNs }) };
}

/** Independent reads of observed/expected endpoints; path equality is not identity.
 * The reader seam permits synthetic drift tests, not trusted runtime observations.
 */
export async function verifyFileSystemIdentity(observedPath: string, expectedPath: string, kind: FileSystemEntryKind,
  label: string, readMetadata: FileSystemMetadataReader = readFileSystemMetadata): Promise<FileSystemMetadata> {
  const observed = await readMetadata(observedPath), expected = await readMetadata(expectedPath);
  need(sameFileSystemIdentity(observed, expected, kind), `${label}: filesystem identity differs, is unknown, linked, or has wrong type`);
  return expected;
}

async function canonicalDirectory(root: string, relative: string): Promise<string> {
  const expected = resolve(await realpath(root), relativePath(relative, "directory"));
  const actual = await realpath(expected);
  need(sameCanonicalPath(actual, expected) && (await lstat(expected)).isDirectory(), `redirected or non-directory path: ${relative}`);
  return actual;
}

/** No symlinks/junctions or unrecorded sidecars in an assembled runtime payload. */
export async function verifyPayloadClosure(root: string, appPath: string, payload: FileIdentity[]): Promise<void> {
  const relativeRoot = posix.dirname(relativePath(appPath, "app"));
  const assembled = await canonicalDirectory(root, relativeRoot);
  const expected = new Set(payload.map(file => relativePath(file.path, "payload")));
  const actual = new Set<string>();
  async function visit(directory: string, relative: string): Promise<void> {
    for (const item of await readdir(directory, { withFileTypes: true })) {
      const path = `${relative}/${item.name}`;
      checkPayloadRuntimeNames(path);
      need(!item.isSymbolicLink(), `payload links are not allowed: ${path}`);
      if (item.isDirectory()) await visit(await canonicalDirectory(root, path), path);
      else {
        need(item.isFile(), `payload is not a regular file: ${path}`);
        const file = await resolveContainedFile(root, path);
        need(sameCanonicalPath(file, resolve(await realpath(root), path)), `redirected payload file: ${path}`);
        need((await lstat(file)).nlink === 1, `payload hard links or unknown link count: ${path}`);
        actual.add(path);
      }
    }
  }
  await visit(assembled, relativeRoot);
  need(actual.size === expected.size && [...actual].every(path => expected.has(path)), "assembled payload file set differs from manifest (missing or extra sidecars)");
}

/** Run artifacts/state must be this run's actual files, not aliases into old runs. */
export async function verifyRunIsolation(root: string, runId: string, stateDir: string, artifacts: FileIdentity[]): Promise<void> {
  need(/^[a-zA-Z0-9][a-zA-Z0-9_-]{7,100}$/.test(runId), "invalid runId");
  const runRoot = `native-prototype/.runtime/${runId}`;
  await canonicalDirectory(root, runRoot);
  need(stateDir.startsWith(`${runRoot}/`) && stateDir.endsWith("/state"), "state directory outside this run-id");
  await canonicalDirectory(root, stateDir);
  const paths = new Set(artifacts.map(entry => entry.path));
  for (const name of REQUIRED_STATE_FILES.values()) paths.add(`${stateDir}/${name}`);
  for (const path of paths) {
    need(path.startsWith(`${runRoot}/`), "artifact outside this run-id");
    const actual = await resolveContainedFile(root, path);
    need(sameCanonicalPath(actual, resolve(await realpath(root), path)), `redirected run file: ${path}`);
    need((await lstat(actual)).nlink === 1, `run hard links or unknown link count: ${path}`);
  }
}

export function validateTrackedInputs(listing: string, inputs: FileIdentity[]): void {
  for (const line of listing.split("\0").filter(Boolean)) {
    need(line.startsWith("H "), `unsupported Git file flags (assume-unchanged/skip-worktree): ${line}`);
    const path = line.slice(2);
    need(inputs.some(file => file.path === path), `tracked source missing from frozen inputs: ${path}`);
  }
}

// Check the very bytes named by the shutdown artifact. The trace is a claim,
// not proof of token elevation, the loaded image, or system-wide ETW cleanup.
async function verifyPrimaryTrace(root: string, binding: Binding, appPath: string): Promise<{ recordedAtUnixMs: number; cwd: string }> {
  const { pid, startedAt, completedAt, trace } = binding.primary;
  let count = 0, first = 0, last = -1, elapsed = 0;
  const { launch, collector } = parseTrace(await readIdentity(root, trace), (stats, label) => {
    const stamp = integer(stats.timestamp, `${label}.timestamp`, 0);
    const seconds = integer(stats.run_time_seconds, `${label}.run_time_seconds`, 0);
    need(stamp > last, `${label}.timestamp must be strictly increasing`);
    // The native monotonic counter truncates to seconds; subsecond samples can tie.
    need(seconds >= elapsed, `${label}.run_time_seconds moved backwards`);
    for (const key of ["cpu_usage", "gpu_usage", "memory_usage"]) {
      const value = stats[key];
      need(value === null || Number.isFinite(value), `${label}.${key} must be a finite number or null`);
    }
    if (count === 0) first = stamp;
    last = stamp; elapsed = seconds; count++;
  });
  need(launch.pid === pid, "primary trace PID differs from launch.pid");
  need(launch.recordedAtUnixMs >= startedAt && launch.recordedAtUnixMs <= completedAt, "primary trace launch outside report time window");
  need(collector.result === null && collector.cleanupError === null, "primary trace collector-stop reports an error");
  need(count >= 2, "primary trace requires at least two samples for hardware-live-and-missing");
  need(first >= launch.recordedAtUnixMs && last <= completedAt, "primary trace sample outside launch-to-completion window");
  for (const [key, expected, kind] of [
    ["image", appPath, "file"], ["resources", dirname(appPath), "directory"],
    ["state", resolve(root, binding.stateDir), "directory"], ["trace", resolve(root, trace.path), "file"],
  ] as const) {
    const observed = launch.paths[key];
    for (const path of new Set([observed.requested, observed.canonical])) {
      need(sameCanonicalPath(path, expected), `primary trace paths.${key} differs from candidate or run`);
      await verifyFileSystemIdentity(path, expected, kind, `primary trace paths.${key}`);
    }
  }
  return { recordedAtUnixMs: launch.recordedAtUnixMs, cwd: launch.paths.cwd.canonical };
}

export async function verifyEvidence(root: string, candidatePath: string, reportPath: string,
  readMetadata: FileSystemMetadataReader = readFileSystemMetadata): Promise<{ status: "passed"; runId: string; candidateSha256: string }> {
  const manifestFile = await resolveContainedFile(root, candidatePath), reportFile = await resolveContainedFile(root, reportPath);
  const raw = await Bun.file(manifestFile).arrayBuffer(), reportBytes = await Bun.file(reportFile).arrayBuffer();
  need(raw.byteLength <= 8 * 1024 * 1024 && reportBytes.byteLength <= 8 * 1024 * 1024, "evidence JSON too large");
  const candidateHash = sha256(raw);
  const binding = validateBinding(JSON.parse(new TextDecoder().decode(raw)), JSON.parse(new TextDecoder().decode(reportBytes)), candidateHash);
  const canonicalRoot = await realpath(root);
  need(sameCanonicalPath(await realpath(git(root, ["rev-parse", "--show-toplevel"])), canonicalRoot), "root is not repository root");
  need(git(root, ["rev-parse", "HEAD"]) === binding.revision, "current revision differs from frozen candidate");
  need(git(root, ["status", "--porcelain=v1", "--untracked-files=all"]) === "", "working tree is not clean; do not certify another source state");
  need(Bun.version === binding.bunVersion, "Bun version differs from candidate toolchain");
  validateTrackedInputs(git(root, ["ls-files", "-v", "-z"]), binding.inputs);
  const runFiles = binding.snapshot ? [...binding.artifacts, binding.snapshot] : binding.artifacts;
  await verifyPayloadClosure(root, binding.app.path, binding.payload);
  await verifyRunIsolation(root, binding.runId, binding.stateDir, runFiles);
  await verifyIdentities(root, binding.files.filter(file => file.path !== binding.primary.trace.path));
  const appPath = await resolveContainedFile(root, binding.app.path);
  const portable = binding.policyVersion === 3 ? await import("./verify-portable.ts") : undefined;
  async function readIndependentDirectory(path: string, label: string) {
    let canonical: string;
    try { canonical = await portable!.resolveIndependentDirectory(canonicalRoot, path); }
    catch (error) { throw new Error(`${label}: ${error instanceof Error ? error.message : String(error)}`); }
    need(sameCanonicalPath(canonical, path), `${label}: redirected or noncanonical`);
    const info = await lstat(canonical, { bigint: true });
    need(info.isDirectory() && !info.isSymbolicLink() && typeof info.dev === "bigint" && info.dev > 0n
      && typeof info.ino === "bigint" && info.ino > 0n && typeof info.birthtimeNs === "bigint" && info.birthtimeNs >= 0n,
      `${label}: replaced, linked, or unknown filesystem identity`);
    return { root: canonical, stamp: { dev: String(info.dev), ino: String(info.ino), birthtimeNs: String(info.birthtimeNs) } };
  }
  let expectedApp = appPath;
  let external: undefined | {
    root: string; stamp: SnapshotStamp; snapshot: PrelaunchSnapshot; verifyCopy: () => Promise<void>;
    cwd?: { root: string; stamp: SnapshotStamp };
  };
  if (binding.policyVersion === 3) {
    const snapshotRaw = await readIdentity(canonicalRoot, binding.snapshot!);
    need(snapshotRaw.byteLength <= MAX_SNAPSHOT_BYTES, "copyBinding.snapshot exceeds 256 KiB");
    const snapshot = parsePrelaunchSnapshot(snapshotRaw, candidateHash, binding.payload.length);
    const copy = await readIndependentDirectory(binding.copyRoot!, "launch.copyRoot");
    need(sameCanonicalPath(snapshot.extractionRoot, copy.root), "snapshot extraction path mismatch");
    need(sameStamp(snapshot.directories.extraction, copy.stamp), "snapshot extraction directory identity mismatch");
    const verifyCopy = async () => {
      const result = await portable!.verifyPortable(canonicalRoot, candidatePath, copy.root, candidateHash);
      need(result.candidateSha256 === candidateHash && result.files === binding.payload.length, "external copy candidate or file count mismatch");
      need(sameCanonicalPath(result.extractionRoot, copy.root), "external copy root changed during verification");
    };
    await verifyCopy();
    expectedApp = join(copy.root, posix.basename(binding.app.path));
    external = { root: copy.root, stamp: copy.stamp, snapshot, verifyCopy };
  }
  async function bindLaunchPaths(expectedApp: string) {
    // Retain canonical/ASCII restrictions. Metadata can only tighten, never widen.
    need(sameCanonicalPath(await realpath(binding.image), expectedApp), "recorded launched image differs from candidate app");
    need(sameCanonicalPath(await realpath(binding.resourceRoot), dirname(expectedApp)), "resourceRoot must be the assembled candidate directory");
    return {
      image: await verifyFileSystemIdentity(binding.image, expectedApp, "file", "recorded launched image", readMetadata),
      resources: await verifyFileSystemIdentity(binding.resourceRoot, dirname(expectedApp), "directory", "resourceRoot", readMetadata),
    };
  }
  const firstLaunch = await bindLaunchPaths(expectedApp);
  const traceInfo = await verifyPrimaryTrace(canonicalRoot, binding, expectedApp);
  if (external) {
    need(binding.frozenAt <= external.snapshot.startedAt, "snapshot predates frozen candidate");
    need(external.snapshot.finishedAt <= traceInfo.recordedAtUnixMs, "snapshot time inconsistent with launch");
    const cwd = await readIndependentDirectory(traceInfo.cwd, "trace paths.cwd");
    need(sameCanonicalPath(external.snapshot.workingDirectory, cwd.root), "snapshot cwd path mismatch");
    need(sameStamp(external.snapshot.directories.cwd, cwd.stamp), "snapshot cwd directory identity mismatch");
    need(!relatedPath(external.root, cwd.root) && !relatedPath(cwd.root, external.root), "launch.copyRoot and trace cwd must be mutually independent");
    external.cwd = cwd;
  }
  // Recheck JSON and identities after reads: accidental edits during validation cannot pass.
  need(sha256(await Bun.file(manifestFile).arrayBuffer()) === candidateHash, "candidate changed during verification");
  need(sha256(await Bun.file(reportFile).arrayBuffer()) === sha256(reportBytes), "report changed during verification");
  await verifyIdentities(root, binding.files);
  await verifyPayloadClosure(root, binding.app.path, binding.payload);
  await verifyRunIsolation(root, binding.runId, binding.stateDir, runFiles);
  validateTrackedInputs(git(root, ["ls-files", "-v", "-z"]), binding.inputs);
  need(git(root, ["rev-parse", "HEAD"]) === binding.revision && git(root, ["status", "--porcelain=v1", "--untracked-files=all"]) === "", "source changed during verification");
  const finalApp = await resolveContainedFile(root, binding.app.path);
  need(sameCanonicalPath(finalApp, appPath), "candidate app path changed during verification");
  const finalLaunch = await bindLaunchPaths(expectedApp);
  need(sameFileSystemIdentity(firstLaunch.image, finalLaunch.image, "file"), "recorded launched image filesystem identity changed during verification");
  need(sameFileSystemIdentity(firstLaunch.resources, finalLaunch.resources, "directory"), "resourceRoot filesystem identity changed during verification");
  if (external) {
    await external.verifyCopy();
    const copyAfter = await readIndependentDirectory(external.root, "launch.copyRoot");
    need(sameCanonicalPath(copyAfter.root, external.root), "launch.copyRoot changed during verification");
    need(sameStamp(external.stamp, copyAfter.stamp), "launch.copyRoot replaced or changed during verification");
    const cwdAfter = await readIndependentDirectory(external.cwd!.root, "trace paths.cwd");
    need(sameCanonicalPath(cwdAfter.root, external.cwd!.root), "trace cwd changed during verification");
    need(sameStamp(external.cwd!.stamp, cwdAfter.stamp), "trace cwd replaced or changed during verification");
  }
  // Repeated metadata snapshots detect drift, not hostile TOCTOU, PID identity,
  // actual loaded modules/bytes, or every reparse-point race.
  return { status: "passed", runId: binding.runId, candidateSha256: candidateHash };
}
if (import.meta.main) {
  try {
    const [root, candidate, report, ...extra] = Bun.argv.slice(2);
    need(root && candidate && report && extra.length === 0, "usage: bun tools/evidence.ts ABSOLUTE_REPO_ROOT RELATIVE_CANDIDATE_JSON RELATIVE_REPORT_JSON");
    console.log(JSON.stringify(await verifyEvidence(root, candidate, report), null, 2));
  } catch (error) {
    console.error(JSON.stringify({ status: "blocked", reason: error instanceof Error ? error.message : String(error) }));
    process.exitCode = 1;
  }
}
