// Read-only binding of synthetic/native launch-paths claims to independently
// extracted content. Never executes products, bridges, Git, or an evidence gate.
import { lstat, realpath } from "node:fs/promises";
import path from "node:path";
import { readFileSystemMetadata, sameFileSystemIdentity, sha256, verifyFileSystemIdentity,
  type FileSystemEntryKind, type FileSystemMetadataReader } from "./evidence.ts";
import { resolveContainedFile, sameCanonicalPath as samePath } from "./lib/paths.ts";
import { resolveIndependentDirectory, verifyPortable } from "./verify-portable.ts";
import { MAX_TRACE_BYTES, localAbsolute, need, object, parseTrace, type Collector, type Observation } from "./lib/launch-trace.ts";
export { MAX_TRACE_BYTES } from "./lib/launch-trace.ts";

const MAX_CANDIDATE_BYTES = 8 * 1024 * 1024;
export type LaunchPathsResult = {
  status: "path-binding-consistent"; release: "blocked";
  candidateSha256: string; traceSha256: string; traceBytes: number;
  pid: number; recordedAtUnixMs: number;
  extractionRoot: string; stateRoot: string; workingDirectory: string;
  tracePath: string; files: number; collector: Collector;
};
function ancestorOrSame(a: string, b: string): boolean {
  // Both inputs are already native canonical absolute roots. Do not let
  // path.win32.relative introduce its own wider Unicode lowercase comparison.
  const prefix = a.endsWith(path.sep) ? a : `${a}${path.sep}`;
  return samePath(a, b) || samePath(b.slice(0, prefix.length), prefix);
}
export function disjoint(a: string, b: string, label = "stateRoot and extractionRoot"): void {
  need(!ancestorOrSame(a, b) && !ancestorOrSame(b, a), `${label} must be mutually independent (no equality, ancestor, or descendant)`);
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
export function unchanged(a: Stamp, b: Stamp, label: string): void {
  need(JSON.stringify(a) === JSON.stringify(b), `${label} replaced or changed during verification`);
}
export async function directory(repository: string, root: string): Promise<{ root: string; stamp: Stamp }> {
  localAbsolute(root, "directoryRoot");
  const canonical = await resolveIndependentDirectory(repository, root);
  need(samePath(canonical, root), "directoryRoot canonical Unicode spelling differs from requested root");
  const info = await lstat(canonical, { bigint: true });
  need(info.isDirectory() && !info.isSymbolicLink(), "directoryRoot replaced or redirected");
  return { root: canonical, stamp: launchPathStamp(info) };
}
function limitLabel(maximum: number): string {
  if (maximum === MAX_TRACE_BYTES) return "32 MiB (MAX_TRACE_BYTES=33554432); no truncation";
  return maximum === MAX_CANDIDATE_BYTES ? "8 MiB" : `${maximum} bytes`;
}
async function checkedFile(root: string, relative: string, label: string, maximum: number): Promise<{ file: string; stamp: Stamp }> {
  const file = await resolveContainedFile(root, relative), lexical = path.join(root, ...relative.split("/"));
  need(samePath(file, lexical), `${label} path is redirected or noncanonical`);
  const info = await lstat(file, { bigint: true });
  need(info.isFile() && !info.isSymbolicLink() && info.nlink === 1n, `${label} must be a single-linked regular file`);
  need(info.size <= BigInt(maximum), `${label} exceeds ${limitLabel(maximum)}`);
  for (let current = path.dirname(lexical); ; current = path.dirname(current)) {
    const parent = await lstat(current);
    need(parent.isDirectory() && !parent.isSymbolicLink() && samePath(await realpath(current), current), `${label} ancestor is redirected or non-directory`);
    if (samePath(current, root)) break;
    need(path.dirname(current) !== current, `${label} ancestor escaped root`);
  }
  return { file, stamp: launchPathStamp(info, true) };
}
export async function readFile(root: string, relative: string, label: string, maximum: number) {
  canonicalRelative(relative, label);
  const before = await checkedFile(root, relative, label, maximum);
  const raw = await Bun.file(before.file).arrayBuffer();
  need(raw.byteLength <= maximum, `${label} exceeds ${limitLabel(maximum)}`);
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
  return (await inspectLaunchPaths(repositoryRoot, candidatePath, extractionRoot, stateRoot, traceRelativePath, undefined, readMetadata)).result;
}

// Keep the directory identities from the same two passes that checked the trace.
export async function inspectLaunchPaths(repositoryRoot: string, candidatePath: string, extractionRoot: string, stateRoot: string, traceRelativePath: string,
  pins?: { candidate: string; trace: string }, readMetadata: FileSystemMetadataReader = readFileSystemMetadata) {
  canonicalRelative(traceRelativePath, "traceRelativePath");
  canonicalRelative(candidatePath, "candidatePath");
  const firstExtraction = await directory(repositoryRoot, extractionRoot), firstState = await directory(repositoryRoot, stateRoot);
  disjoint(firstExtraction.root, firstState.root);
  const repository = await realpath(repositoryRoot), repositoryStamp = launchPathStamp(await lstat(repository, { bigint: true }));
  const initialCandidate = await checkedFile(repository, candidatePath, "candidate", MAX_CANDIDATE_BYTES);
  const firstPortable = await verifyPortable(repositoryRoot, candidatePath, extractionRoot, pins?.candidate);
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
  need(!pins || firstTrace.sha256 === pins.trace, "trace SHA-256 mismatch");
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
  const result: LaunchPathsResult = { status: "path-binding-consistent", release: "blocked", candidateSha256: firstPortable.candidateSha256,
    traceSha256: firstTrace.sha256, traceBytes: firstTrace.raw.byteLength, pid: launch.pid, recordedAtUnixMs: launch.recordedAtUnixMs,
    extractionRoot: secondExtraction.root, stateRoot: secondState.root, workingDirectory: secondCwd.root,
    tracePath: secondTrace.file, files: firstPortable.files, collector };
  return { result, directories: { extraction: secondExtraction.stamp, state: secondState.stamp, cwd: secondCwd.stamp } };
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
