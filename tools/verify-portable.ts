// Read-only content check of an already independently extracted frozen payload.
// Never launches a product, bridge, shell, extraction tool, Git, or evidence gate.
import { lstat, readdir, realpath } from "node:fs/promises";
import path from "node:path";
import { checkPayloadRuntimeNames, REQUIRED_PAYLOAD_FILES, sha256, type FileIdentity } from "./evidence.ts";
import { resolveContainedFile, sameCanonicalPath } from "./lib/paths.ts";
import { validateNet10BridgePayload } from "./lib/net10-bridge.ts";

type Obj = Record<string, unknown>;
type Payload = FileIdentity & { role: string };
export type PortableResult = {
  status: "content-verified";
  release: "blocked";
  candidateSha256: string;
  extractionRoot: string;
  files: number;
};
const MAX_CANDIDATE_BYTES = 8 * 1024 * 1024;
function need(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}
function object(value: unknown, label: string): Obj {
  need(value !== null && typeof value === "object" && !Array.isArray(value), `${label}: expected object`);
  return value as Obj;
}
function canonicalRelative(value: unknown, label: string): string {
  need(typeof value === "string" && value.length > 0, `${label}: expected nonempty path`);
  const segments = value.split("/");
  need(!path.posix.isAbsolute(value) && !path.win32.isAbsolute(value)
    && !/[\\\x00-\x1f\x7f-\x9f<>:"|?*]/.test(value)
    && !segments.some(part => !part || part === "." || part === ".." || /[. ]$/.test(part)
      || /^(?:con|prn|aux|nul|conin\$|conout\$|clock\$|com[1-9¹²³]|lpt[1-9¹²³])(?: *\.|$)/i.test(part)),
  `${label}: expected canonical forward-relative path`);
  return value;
}
function ancestorOrSame(a: string, b: string): boolean {
  const relative = path.relative(a, b);
  return relative === "" || (relative !== ".." && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative));
}
function validatePayload(value: unknown): { files: Payload[]; assembled: string } {
  const candidate = object(value, "candidate");
  need(candidate.schemaVersion === 1, "unsupported schemaVersion");
  need(candidate.policyVersion === 2 || candidate.policyVersion === 3, "unsupported policyVersion");
  const source = object(candidate.source, "candidate.source");
  // Syntactic claims only: this check does NOT authenticate Git, inputs, builds,
  // tool versions, or the freezing timestamp. The full evidence gate remains separate.
  need(typeof source.revision === "string" && /^[a-f0-9]{40}$/.test(source.revision)
    && source.clean === true, "source must claim a 40-lowercase-hex revision and clean true (not Git authentication)");
  need(Array.isArray(candidate.payload) && candidate.payload.length > 0, "payload: expected nonempty array");
  const nodes = new Map<string, { path: string; kind: "file" | "directory" }>();
  function register(relative: string, kind: "file" | "directory"): void {
    const key = relative.toLowerCase(), prior = nodes.get(key);
    need(!prior || (kind === "directory" && prior.kind === kind && prior.path === relative),
      `payload duplicate, case conflict, or file/directory conflict: ${relative}`);
    nodes.set(key, { path: relative, kind });
  }
  const files = candidate.payload.map((value, index): Payload => {
    const item = object(value, `payload[${index}]`);
    const relative = canonicalRelative(item.path, `payload[${index}].path`);
    need(typeof item.sha256 === "string" && /^[a-fA-F0-9]{64}$/.test(item.sha256), `payload[${index}].sha256: expected 64-hex SHA-256`);
    need(typeof item.bytes === "number" && Number.isSafeInteger(item.bytes) && item.bytes > 0,
      `payload[${index}].bytes: expected positive safe integer`);
    need(typeof item.role === "string" && item.role.trim().length > 0 && item.role.trim() === item.role
      && !/[\x00-\x1f\x7f-\x9f]/.test(item.role), `payload[${index}].role: expected nonempty canonical string`);
    checkPayloadRuntimeNames(relative);
    const segments = relative.split("/");
    for (let length = 1; length < segments.length; length++) register(segments.slice(0, length).join("/"), "directory");
    register(relative, "file");
    return { path: relative, sha256: item.sha256.toLowerCase(), bytes: item.bytes, role: item.role };
  });
  for (const role of ["app", "bridge", "presentmon"]) {
    need(files.filter(file => file.role === role).length === 1, `payload requires exactly one ${role}`);
  }
  const app = files.find(file => file.role === "app")!;
  const assembled = path.posix.dirname(app.path);
  need(assembled !== "." && app.path.endsWith(".exe"), "app must be an EXE in a dedicated assembled directory");
  for (const [role, suffix] of [["bridge", "lhm-bridge.exe"], ["presentmon", "tools/PresentMon-2.6.0-x64.exe"]]) {
    need(files.find(file => file.role === role)!.path === `${assembled}/${suffix}`, `wrong runtime layout for ${role}`);
  }
  for (const file of files) need(file.path.startsWith(`${assembled}/`), `payload outside assembled directory: ${file.path}`);
  for (const suffix of REQUIRED_PAYLOAD_FILES) {
    need(files.some(file => file.path === `${assembled}/${suffix}`), `missing required payload file ${suffix}`);
  }
  validateNet10BridgePayload(assembled, files);
  return { files, assembled };
}
async function canonicalRepository(root: string): Promise<string> {
  need(path.isAbsolute(root) && (process.platform !== "win32"
    || /^(?:[a-z]:[\\/]|[\\/]{2}[^\\/]+[\\/][^\\/]+)/i.test(root)),
  "repositoryRoot must be an absolute directory path");
  const canonical = await realpath(root);
  need((await lstat(canonical)).isDirectory(), "repositoryRoot must be a directory");
  return canonical;
}
async function independentRoot(repository: string, root: string): Promise<string> {
  // Local native absolute paths only: do not silently normalize '.', '..', trailing
  // separators, Windows drive-relative/root-relative, UNC, or device namespace paths.
  need(path.isAbsolute(root) && (process.platform !== "win32" || /^[a-z]:\\/i.test(root))
    && sameCanonicalPath(root, path.resolve(root)), "extractionRoot must be a canonical local absolute path");
  const canonical = await realpath(root);
  need(sameCanonicalPath(canonical, root), "extractionRoot is redirected or noncanonical");
  need(!ancestorOrSame(repository, canonical) && !ancestorOrSame(canonical, repository),
    "extractionRoot must be independent: no repository ancestor, descendant, or equality");
  // lstat each ancestor as well, rejecting redirectors Node can identify even where
  // a filesystem's realpath representation alone would not expose one.
  for (let current = root; ; current = path.dirname(current)) {
    const info = await lstat(current);
    need(!info.isSymbolicLink() && info.isDirectory(), `redirected or non-directory extraction ancestor: ${current}`);
    if (path.dirname(current) === current) break;
  }
  return canonical;
}
/** Reuse the same strict local/independent/canonical directory checks; no execution proof. */
export async function resolveIndependentDirectory(repositoryRoot: string, directoryRoot: string): Promise<string> {
  return independentRoot(await canonicalRepository(repositoryRoot), directoryRoot);
}
async function candidateBytes(repository: string, relative: string): Promise<ArrayBuffer> {
  const file = await resolveContainedFile(repository, relative);
  need(sameCanonicalPath(file, path.join(repository, ...relative.split("/"))), "candidate path is redirected");
  const info = await lstat(file);
  need(info.isFile() && !info.isSymbolicLink() && info.nlink === 1, "candidate must be a single-linked regular file");
  need(info.size <= MAX_CANDIDATE_BYTES, "candidate JSON exceeds 8 MiB");
  const raw = await Bun.file(file).arrayBuffer();
  need(raw.byteLength <= MAX_CANDIDATE_BYTES, "candidate JSON exceeds 8 MiB");
  return raw;
}
async function verifyClosure(repository: string, root: string, files: FileIdentity[]): Promise<void> {
  await independentRoot(repository, root);
  const expected = new Map(files.map(file => [file.path, file]));
  const directories = new Set<string>();
  for (const file of files) {
    const parts = file.path.split("/");
    for (let length = 1; length < parts.length; length++) directories.add(parts.slice(0, length).join("/"));
  }
  const actual = new Set<string>(), seen = new Map<string, string>();
  async function visit(directory: string, parent: string): Promise<void> {
    const directoryInfo = await lstat(directory);
    need(directoryInfo.isDirectory() && !directoryInfo.isSymbolicLink()
      && sameCanonicalPath(await realpath(directory), directory), `redirected extraction directory: ${parent || "."}`);
    for (const entry of await readdir(directory, { withFileTypes: true })) {
      const relative = canonicalRelative(parent ? `${parent}/${entry.name}` : entry.name, "extracted path");
      checkPayloadRuntimeNames(relative);
      const key = relative.toLowerCase();
      need(!seen.has(key), `extraction case conflict: ${relative}`);
      seen.set(key, relative);
      const file = path.join(root, ...relative.split("/")), info = await lstat(file);
      need(!entry.isSymbolicLink() && !info.isSymbolicLink()
        && sameCanonicalPath(await realpath(file), file), `redirected extraction entry (symlink/junction/reparse): ${relative}`);
      if (info.isDirectory()) {
        // Stricter than a file-only manifest: unlisted directories, including empty
        // ones, are rejected. All legitimate parent directories are implied by files.
        need(directories.has(relative), `unlisted extraction directory (including empty directories): ${relative}`);
        await visit(file, relative);
      } else {
        need(info.isFile() && entry.isFile(), `extraction entry is not a regular file: ${relative}`);
        need(info.nlink === 1, `extraction hard links or unknown link count: ${relative}`);
        const identity = expected.get(relative);
        need(identity, `extra extraction file: ${relative}`);
        need(info.size === identity.bytes, `file bytes mismatch: ${relative}`);
        const raw = await Bun.file(file).arrayBuffer();
        need(raw.byteLength === identity.bytes && sha256(raw) === identity.sha256, `file bytes/hash mismatch: ${relative}`);
        actual.add(relative);
      }
    }
  }
  await visit(root, "");
  need(actual.size === expected.size && [...expected.keys()].every(file => actual.has(file)), "missing extraction file(s): file closure differs from payload");
}

/** Content identity only, NOT evidence of ZIP origin/extraction, UI/game behavior,
 * licensing, ETW, Git/build provenance, or full acceptance. No files are written.
 * Repeated reads catch accidental drift, not hostile concurrent mutation; this is
 * not a filesystem sandbox. Redirectors are rejected to the extent Node exposes them.
 */
export async function verifyPortable(repositoryRoot: string, candidatePath: string, extractionRoot: string,
  expectedCandidateSha256?: string): Promise<PortableResult> {
  canonicalRelative(candidatePath, "candidatePath");
  need(expectedCandidateSha256 === undefined || (typeof expectedCandidateSha256 === "string"
    && expectedCandidateSha256.length === 64 && /^[a-fA-F0-9]{64}$/.test(expectedCandidateSha256)),
    "expectedCandidateSha256 must be a 64-hex SHA-256");
  const repository = await canonicalRepository(repositoryRoot);
  await independentRoot(repository, extractionRoot);
  const raw = await candidateBytes(repository, candidatePath), candidateSha256 = sha256(raw);
  need(expectedCandidateSha256 === undefined || candidateSha256 === expectedCandidateSha256.toLowerCase(),
    "candidate SHA-256 does not match expectedCandidateSha256");
  const { files, assembled } = validatePayload(JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(raw)));
  const mapped = files.map(file => ({ ...file, path: file.path.slice(assembled.length + 1) }));
  await verifyClosure(repository, extractionRoot, mapped);
  need(sha256(await candidateBytes(repository, candidatePath)) === candidateSha256, "candidate changed during verification");
  await verifyClosure(repository, extractionRoot, mapped);
  need(sha256(await candidateBytes(repository, candidatePath)) === candidateSha256, "candidate changed during verification");
  const canonicalExtraction = await independentRoot(repository, extractionRoot);
  return { status: "content-verified", release: "blocked", candidateSha256, extractionRoot: canonicalExtraction, files: files.length };
}
if (import.meta.main) {
  try {
    const [root, candidate, extracted, expectedCandidateSha256, ...extra] = Bun.argv.slice(2);
    need(root && candidate && extracted && extra.length === 0,
      "usage: bun tools/verify-portable.ts ABSOLUTE_REPO_ROOT RELATIVE_CANDIDATE_JSON ABSOLUTE_EXTRACTED_ROOT [EXPECTED_CANDIDATE_SHA256]");
    console.log(JSON.stringify(await verifyPortable(root, candidate, extracted, expectedCandidateSha256)));
  } catch (error) {
    console.error(JSON.stringify({ status: "blocked", release: "blocked", reason: error instanceof Error ? error.message : String(error) }));
    process.exitCode = 1;
  }
}
