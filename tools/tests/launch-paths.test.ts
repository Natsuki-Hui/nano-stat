import { expect, test } from "bun:test";
import { link, lstat, mkdir, mkdtemp, readdir, realpath, rename, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { REQUIRED_PAYLOAD_FILES, readFileSystemMetadata, sha256, verifyFileSystemIdentity,
  type FileIdentity, type FileSystemMetadataReader } from "../evidence.ts";
import { launchPathStamp, MAX_TRACE_BYTES, verifyLaunchPaths } from "../verify-launch-paths.ts";
import { verifyLaunchSession } from "../verify-launch-session.ts";
import { verifyPrelaunch } from "../verify-prelaunch.ts";

// Only unique system-temp directories, fake EXE strings, and synthetic JSONL.
// Keep fixtures. No product/bridge/Git/extraction/copy/install or real evidence.
const CANDIDATE = "metadata/candidate.json", TRACE = "logs/session.jsonl", ASSEMBLED = "frozen/assembled";
type Obj = Record<string, unknown>;
type Observation = { requested: string | null; canonical: string | null; error: string | null };
type Launch = { event: string; schemaVersion: number; pid: number; recordedAtUnixMs: number;
  paths: Record<"image" | "resources" | "state" | "cwd" | "trace", Observation> };
type Payload = FileIdentity & { role: string };
type Candidate = { schemaVersion: number; policyVersion: number; source: { revision: string; clean: boolean }; payload: Payload[] };
type Fixture = { base: string; repository: string; extracted: string; state: string; work: string; outside: string; cliCwd: string;
  candidate: Candidate; launch: Launch; events: Obj[] };
function identity(relative: string, content: string): FileIdentity {
  const raw = new TextEncoder().encode(content);
  return { path: relative, bytes: raw.byteLength, sha256: sha256(raw.buffer) };
}
function observed(value: string): Observation { return { requested: value, canonical: value, error: null }; }
function traceFile(f: Fixture): string { return path.join(f.state, ...TRACE.split("/")); }
async function writeTrace(f: Fixture, events: unknown[] = f.events): Promise<void> {
  await writeFile(traceFile(f), events.map(event => JSON.stringify(event)).join("\n") + "\n");
}
async function writeCandidate(f: Fixture): Promise<void> { await writeFile(path.join(f.repository, CANDIDATE), JSON.stringify(f.candidate)); }
async function fixture(): Promise<Fixture> {
  const base = await realpath(await mkdtemp(path.join(tmpdir(), "nanostat-launch-paths-owned-")));
  const repository = path.join(base, "repo"), extracted = path.join(base, "extract"), state = path.join(base, "state");
  const work = path.join(base, "observed-cwd"), outside = path.join(base, "outside"), cliCwd = path.join(base, "verifier-cwd");
  for (const directory of [repository, extracted, state, work, outside, cliCwd, path.join(repository, "metadata"), path.join(state, "logs")]) await mkdir(directory);
  const runtime = [["app.exe", "app"], ["lhm-bridge.exe", "bridge"], ["tools/PresentMon-2.6.0-x64.exe", "presentmon"],
    ...REQUIRED_PAYLOAD_FILES.map(file => [file, "notice"]), ["assets/theme.txt", "resource"]];
  const payload: Payload[] = [];
  for (const [suffix, role] of runtime) {
    const content = `synthetic placeholder only: ${suffix}`;
    payload.push({ ...identity(`${ASSEMBLED}/${suffix}`, content), role: role! });
    const file = path.join(extracted, suffix!); await mkdir(path.dirname(file), { recursive: true }); await writeFile(file, content);
  }
  const candidate = { schemaVersion: 1, policyVersion: 2, source: { revision: "b".repeat(40), clean: true }, payload };
  const launch: Launch = { event: "launch-paths", schemaVersion: 1, pid: 123, recordedAtUnixMs: Date.now(), paths: {
    image: observed(path.join(extracted, "app.exe")), resources: observed(extracted), state: observed(state),
    cwd: observed(work), trace: observed(path.join(state, ...TRACE.split("/"))),
  } };
  const events: Obj[] = [launch, { event: "collector-start", pid: launch.pid, elevated: true, bridge_started: false,
    presentmon_configured: false, notices: ["synthetic; hardware is not authenticated"] },
    { event: "sample", stats: { cpu_usage: -999, game: "invented fixture" } }, { event: "collector-stop", result: null, cleanup_error: null }];
  const f = { base, repository, extracted, state, work, outside, cliCwd, candidate, launch, events };
  await writeCandidate(f); await writeTrace(f); return f;
}
function verify(f: Fixture) { return verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, f.state, TRACE); }
async function snapshot(root: string): Promise<string> {
  const rows: unknown[] = [];
  async function visit(directory: string, relative: string): Promise<void> {
    const entries = await readdir(directory, { withFileTypes: true });
    for (const entry of entries.sort((a, b) => a.name.localeCompare(b.name))) {
      const file = path.join(directory, entry.name), name = relative ? `${relative}/${entry.name}` : entry.name;
      const info = await lstat(file);
      rows.push([name, info.mode, info.size, info.nlink, info.mtimeMs,
        info.isSymbolicLink() ? "link" : info.isFile() ? sha256(await Bun.file(file).arrayBuffer()) : "directory"]);
      if (info.isDirectory() && !info.isSymbolicLink()) await visit(file, name);
    }
  }
  await visit(root, ""); return JSON.stringify(rows);
}
async function rejectedWithoutWrite(f: Fixture, message?: string): Promise<void> {
  const before = await snapshot(f.base);
  if (message) await expect(verify(f)).rejects.toThrow(message); else await expect(verify(f)).rejects.toThrow();
  expect(await snapshot(f.base)).toBe(before);
}
// Empirically confirmed on this Windows filesystem; do not invent equivalence
// claims for other platforms. Failure to create either real directory is a failure.
const windowsUnicodeTest = process.platform === "win32" ? test : test.skip;
windowsUnicodeTest("Windows Unicode real filesystem probe: K and Kelvin sign are distinct directories", async () => {
  const f = await fixture(), ascii = path.join(f.base, "K"), kelvin = path.join(f.base, "K");
  await mkdir(ascii); await mkdir(kelvin);
  const a = await lstat(ascii), b = await lstat(kelvin), names = await readdir(f.base);
  console.info(JSON.stringify({ unicodeProbe: "K-vs-U+212A", platform: process.platform, root: f.base,
    ascii: { canonical: await realpath(ascii), dev: a.dev, ino: a.ino }, kelvin: { canonical: await realpath(kelvin), dev: b.dev, ino: b.ino },
    bothNamesPresent: names.includes("K") && names.includes("K"), javascriptLowercaseEqual: ascii.toLowerCase() === kelvin.toLowerCase() }));
  expect(names.includes("K") && names.includes("K")).toBe(true); expect(a.ino).not.toBe(b.ino);
});

for (const field of ["image", "resources"] as const) {
  windowsUnicodeTest(`rejects real Unicode K/U+212A independent ${field} mismatch`, async () => {
    const f = await fixture(), ascii = path.join(f.base, "K"), kelvin = path.join(f.base, "K");
    await rename(f.extracted, ascii); f.extracted = ascii; await mkdir(kelvin);
    const alternateImage = path.join(kelvin, "app.exe"); await writeFile(alternateImage, "different synthetic EXE placeholder, never launched");
    expect((await lstat(ascii)).ino).not.toBe((await lstat(kelvin)).ino);
    f.launch.paths.image = observed(path.join(ascii, "app.exe")); f.launch.paths.resources = observed(ascii);
    f.launch.paths[field] = observed(await realpath(field === "image" ? alternateImage : kelvin)); await writeTrace(f);
    await expect(verifyFileSystemIdentity(f.launch.paths[field].canonical!, field === "image" ? path.join(ascii, "app.exe") : ascii,
      field === "image" ? "file" : "directory", "real Unicode endpoints")).rejects.toThrow("filesystem identity");
    await rejectedWithoutWrite(f, "independently specified path");
  });
}

windowsUnicodeTest("rejects Unicode requested/canonical disagreement even though JavaScript lowercases both to K", async () => {
  const f = await fixture(), ascii = path.join(f.base, "K"), kelvin = path.join(f.base, "K");
  await rename(f.extracted, ascii); f.extracted = ascii; await mkdir(kelvin);
  await writeFile(path.join(kelvin, "app.exe"), "alternate synthetic EXE placeholder");
  f.launch.paths.image = { requested: path.join(kelvin, "app.exe"), canonical: path.join(ascii, "app.exe"), error: null };
  f.launch.paths.resources = observed(ascii); await writeTrace(f); await rejectedWithoutWrite(f, "requested/canonical");
});
windowsUnicodeTest("accepts truly independent K payload and Kelvin-sign state roots, not a Unicode-folded ancestor", async () => {
  const f = await fixture(), ascii = path.join(f.base, "K"), kelvin = path.join(f.base, "K");
  await rename(f.extracted, ascii); f.extracted = ascii; await rename(f.state, kelvin); f.state = kelvin;
  expect((await lstat(ascii)).ino).not.toBe((await lstat(kelvin)).ino);
  f.launch.paths.image = observed(path.join(ascii, "app.exe")); f.launch.paths.resources = observed(ascii);
  f.launch.paths.state = observed(kelvin); f.launch.paths.trace = observed(traceFile(f)); await writeTrace(f);
  const before = await snapshot(f.base); expect((await verify(f)).release).toBe("blocked"); expect(await snapshot(f.base)).toBe(before);
});
windowsUnicodeTest("ASCII case variants still match the real Windows canonical paths", async () => {
  const f = await fixture();
  for (const observation of Object.values(f.launch.paths)) {
    observation.requested = observation.requested!.replace(/[a-z]/g, character => character.toUpperCase());
    observation.canonical = observation.canonical!.replace(/[a-z]/g, character => character.toUpperCase());
  }
  await writeTrace(f); const before = await snapshot(f.base); expect((await verify(f)).release).toBe("blocked"); expect(await snapshot(f.base)).toBe(before);
});

const exactStampInput = { dev: 2n ** 53n + 3n, ino: 2n ** 53n + 3n, birthtimeNs: 2n ** 53n + 3n,
  size: 2n ** 53n + 3n, mtimeNs: 2n ** 53n + 3n, ctimeNs: 2n ** 53n + 3n };
for (const field of ["dev", "ino"] as const) {
  for (const invalid of [0n, -1n, undefined, null, 7, "7"]) {
    test(`pure stamp rejects unknown/lossy ${field} ${String(invalid)} (${typeof invalid}) for directory and file`, () => {
      for (const file of [false, true]) expect(() => launchPathStamp({ ...exactStampInput, [field]: invalid }, file)).toThrow(`${field} must be a positive bigint`);
    });
  }
}
for (const field of ["birthtimeNs", "size"] as const) {
  for (const invalid of [undefined, null, 7, "7", -1n]) {
    test(`pure stamp rejects invalid ${field} ${String(invalid)} (${typeof invalid}) before String conversion`, () => {
      expect(() => launchPathStamp({ ...exactStampInput, [field]: invalid }, true)).toThrow(`${field} must be a nonnegative bigint`);
      if (field === "birthtimeNs") expect(() => launchPathStamp({ ...exactStampInput, [field]: invalid })).toThrow("birthtimeNs must be a nonnegative bigint");
    });
  }
}
for (const field of ["mtimeNs", "ctimeNs"] as const) {
  for (const invalid of [undefined, null, 7, "7"]) {
    test(`pure file stamp rejects missing/lossy ${field} ${String(invalid)} (${typeof invalid})`, () => {
      expect(() => launchPathStamp({ ...exactStampInput, [field]: invalid }, true)).toThrow(`${field} must be a bigint`);
    });
  }
}
test("pure stamp rejects absent nanosecond fields and unknown metadata objects", () => {
  for (const field of ["birthtimeNs", "mtimeNs", "ctimeNs"] as const) {
    const missing: Obj = { ...exactStampInput }; delete missing[field];
    expect(() => launchPathStamp(missing, true)).toThrow(field);
  }
  for (const invalid of [undefined, null, [], 7, "metadata"]) expect(() => launchPathStamp(invalid)).toThrow("expected object");
});
test("pure stamp permits zero birthtime/size and legitimate negative epoch file timestamps", () => {
  const info = { ...exactStampInput, birthtimeNs: 0n, size: 0n, mtimeNs: -1n, ctimeNs: -2n };
  expect(launchPathStamp(info, true)).toEqual({ dev: String(info.dev), ino: String(info.ino), birthtimeNs: "0", size: "0", mtimeNs: "-1", ctimeNs: "-2" });
  expect(launchPathStamp({ dev: info.dev, ino: info.ino, birthtimeNs: 0n })).toEqual({ dev: String(info.dev), ino: String(info.ino), birthtimeNs: "0" });
});
for (const field of ["dev", "ino", "birthtimeNs", "size", "mtimeNs", "ctimeNs"] as const) {
  test(`pure internal bigint stamp preserves adjacent >2^53 ${field} without JSON bigint serialization`, () => {
    const adjacent = { ...exactStampInput, [field]: exactStampInput[field] + 1n };
    expect(Number(exactStampInput[field])).toBe(Number(adjacent[field]));
    const first = launchPathStamp(exactStampInput, true), second = launchPathStamp(adjacent, true);
    expect(first[field]).toBe(String(exactStampInput[field]));
    expect(JSON.stringify(first)).not.toBe(JSON.stringify(second));
    expect(JSON.parse(JSON.stringify(first))).toEqual(first);
  });
}
test("internal stamps accept real bigint temp metadata while public trace bytes remain a number", async () => {
  const f = await fixture(), info = await lstat(traceFile(f), { bigint: true });
  const stamp = launchPathStamp(info, true);
  expect(stamp.dev).toBe(String(info.dev)); expect(stamp.ino).toBe(String(info.ino));
  expect(stamp.birthtimeNs).toBe(String(info.birthtimeNs)); expect(stamp.size).toBe(String(info.size));
  const result = await verify(f); expect(typeof result.traceBytes).toBe("number");
  expect(BigInt(result.traceBytes)).toBe(info.size); expect(JSON.parse(JSON.stringify(result))).toEqual(result);
});

test("real temp image/resources receive separate initial and final metadata reads without writes", async () => {
  const f = await fixture(), before = await snapshot(f.base), reads = new Map<string, number>();
  const readMetadata: FileSystemMetadataReader = async path => {
    reads.set(path, (reads.get(path) ?? 0) + 1); return readFileSystemMetadata(path);
  };
  expect((await verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, f.state, TRACE, readMetadata)).release).toBe("blocked");
  expect(reads.get(path.join(f.extracted, "app.exe"))).toBe(4); expect(reads.get(f.extracted)).toBe(4);
  expect(await snapshot(f.base)).toBe(before);
});
for (const field of ["image", "resources"] as const) {
  for (const signal of ["ino", "birthtimeNs"] as const) {
    test(`final rebind rejects injected ${field} ${signal} drift, not a live Windows case-sensitive claim`, async () => {
      const f = await fixture(), before = await snapshot(f.base); let reads = 0;
      const target = f.launch.paths[field].canonical!;
      const readMetadata: FileSystemMetadataReader = async path => {
        const info = await readFileSystemMetadata(path);
        if (path === target && ++reads > 2) return { ...info, [signal]: info[signal]! + 1n };
        return info;
      };
      await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, f.state, TRACE, readMetadata)).rejects.toThrow(`${field} filesystem identity changed`);
      expect(reads).toBe(4); expect(await snapshot(f.base)).toBe(before);
    });
  }
  test(`rejects injected unknown ${field} metadata even when both endpoints match`, async () => {
    const f = await fixture(), before = await snapshot(f.base);
    const readMetadata: FileSystemMetadataReader = async path => path === f.launch.paths[field].canonical
      ? { ...await readFileSystemMetadata(path), dev: 0n } : readFileSystemMetadata(path);
    await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, f.state, TRACE, readMetadata)).rejects.toThrow("filesystem identity");
    expect(await snapshot(f.base)).toBe(before);
  });
  windowsUnicodeTest(`ASCII-equal ${field} paths cannot bypass injected distinct metadata (synthetic only, no FS flag)`, async () => {
    const f = await fixture(), upper = f.launch.paths[field].canonical!.replace(/[a-z]/g, character => character.toUpperCase());
    f.launch.paths[field] = observed(upper); await writeTrace(f); const before = await snapshot(f.base);
    const readMetadata: FileSystemMetadataReader = async path => path === upper
      ? { ...await readFileSystemMetadata(path), ino: 2n ** 53n + 3n } : { ...await readFileSystemMetadata(path), ino: 2n ** 53n + 4n };
    await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, f.state, TRACE, readMetadata)).rejects.toThrow("filesystem identity");
    expect(await snapshot(f.base)).toBe(before);
  });
}

test("synthetic path binding is consistent, release blocked, no writes and no hardware truth claim", async () => {
  const f = await fixture(), before = await snapshot(f.base), result = await verify(f);
  expect(result).toEqual({ status: "path-binding-consistent", release: "blocked", candidateSha256: sha256(await Bun.file(path.join(f.repository, CANDIDATE)).arrayBuffer()),
    traceSha256: sha256(await Bun.file(traceFile(f)).arrayBuffer()), traceBytes: (await lstat(traceFile(f))).size, pid: 123, recordedAtUnixMs: f.launch.recordedAtUnixMs,
    extractionRoot: f.extracted, stateRoot: f.state, workingDirectory: f.work, tracePath: traceFile(f), files: f.candidate.payload.length,
    collector: { result: null, cleanupError: null } });
  expect(await snapshot(f.base)).toBe(before);
});
test("collector errors survive successful path consistency; cleanup is not authenticated", async () => {
  const f = await fixture(); f.events[3]!.result = "sampler failed"; f.events[3]!.cleanup_error = "shutdown failed"; await writeTrace(f);
  expect((await verify(f)).collector).toEqual({ result: "sampler failed", cleanupError: "shutdown failed" });
});
test("zero samples and a stale timestamp still only claim path consistency, not frozen-time authenticity", async () => {
  const f = await fixture(); f.launch.recordedAtUnixMs = 0; f.events.splice(2, 1); await writeTrace(f);
  expect((await verify(f)).recordedAtUnixMs).toBe(0);
});
test("multiple samples have no hardcoded hardware plausibility gate", async () => {
  const f = await fixture(); f.events.splice(3, 0, { event: "sample", stats: {} }); await writeTrace(f);
  expect((await verify(f)).release).toBe("blocked");
});
test("uses candidate app basename after portable content validation, not hardcoded app.exe", async () => {
  const f = await fixture(); await rename(path.join(f.extracted, "app.exe"), path.join(f.extracted, "synthetic-name.exe"));
  f.candidate.payload[0]!.path = `${ASSEMBLED}/synthetic-name.exe`; f.launch.paths.image = observed(path.join(f.extracted, "synthetic-name.exe"));
  await writeCandidate(f); await writeTrace(f); expect((await verify(f)).release).toBe("blocked");
});

for (const [label, change, message] of [
  ["wrong schema", (f: Fixture) => { f.launch.schemaVersion = 2; }, "schemaVersion"],
  ["zero PID", (f: Fixture) => { f.launch.pid = 0; }, "positive safe integer"],
  ["fractional PID", (f: Fixture) => { f.launch.pid = 1.1; }, "positive safe integer"],
  ["unsafe PID", (f: Fixture) => { f.launch.pid = Number.MAX_SAFE_INTEGER + 1; }, "positive safe integer"],
  ["negative timestamp", (f: Fixture) => { f.launch.recordedAtUnixMs = -1; }, "nonnegative safe integer"],
  ["fractional timestamp", (f: Fixture) => { f.launch.recordedAtUnixMs = 0.5; }, "nonnegative safe integer"],
  ["unsafe timestamp", (f: Fixture) => { f.launch.recordedAtUnixMs = Number.MAX_SAFE_INTEGER + 1; }, "nonnegative safe integer"],
  ["future timestamp", (f: Fixture) => { f.launch.recordedAtUnixMs = Date.now() + 120_000; }, "60 seconds"],
  ["mismatched PID", (f: Fixture) => { f.events[1]!.pid = 124; }, "PID differs"],
  ["zero collector PID", (f: Fixture) => { f.events[1]!.pid = 0; }, "positive safe integer"],
  ["not elevated", (f: Fixture) => { f.events[1]!.elevated = false; }, "elevated must be true"],
  ["elevated string", (f: Fixture) => { f.events[1]!.elevated = "true"; }, "elevated must be true"],
  ["bad bridge flag", (f: Fixture) => { f.events[1]!.bridge_started = null; }, "flags or notices"],
  ["bad presentmon flag", (f: Fixture) => { f.events[1]!.presentmon_configured = 1; }, "flags or notices"],
  ["bad notices", (f: Fixture) => { f.events[1]!.notices = [3]; }, "flags or notices"],
  ["sample stats array", (f: Fixture) => { f.events[2]!.stats = []; }, "sample.stats"],
  ["bad stop result", (f: Fixture) => { f.events[3]!.result = 1; }, "string or null"],
  ["bad cleanup error", (f: Fixture) => { f.events[3]!.cleanup_error = {}; }, "string or null"],
] as const) {
  test(`rejects ${label}`, async () => { const f = await fixture(); change(f); await writeTrace(f); await rejectedWithoutWrite(f, message); });
}
for (const key of ["event", "schemaVersion", "pid", "recordedAtUnixMs", "paths"] as const) {
  test(`rejects missing launch field ${key}`, async () => { const f = await fixture(); delete (f.launch as Partial<Launch>)[key]; await writeTrace(f); await rejectedWithoutWrite(f); });
}
for (const [label, mutate] of [
  ["launch", (f: Fixture) => { (f.launch as unknown as Obj).unknown = true; }],
  ["paths", (f: Fixture) => { (f.launch.paths as unknown as Obj).unknown = observed(f.work); }],
  ["observation", (f: Fixture) => { (f.launch.paths.image as unknown as Obj).unknown = true; }],
  ["collector-start", (f: Fixture) => { f.events[1]!.unknown = true; }],
  ["sample", (f: Fixture) => { f.events[2]!.pid = 124; }],
  ["collector-stop", (f: Fixture) => { f.events[3]!.unknown = true; }],
] as const) {
  test(`rejects unknown ${label} field`, async () => { const f = await fixture(); mutate(f); await writeTrace(f); await rejectedWithoutWrite(f, "unknown or missing fields"); });
}
for (const field of ["image", "resources", "state", "cwd", "trace"] as const) {
  test(`rejects missing path ${field}`, async () => { const f = await fixture(); delete (f.launch.paths as Partial<Launch["paths"]>)[field]; await writeTrace(f); await rejectedWithoutWrite(f, "unknown or missing fields"); });
  for (const member of ["requested", "canonical", "error"] as const) {
    test(`rejects missing ${field}.${member}`, async () => { const f = await fixture(); delete (f.launch.paths[field] as Partial<Observation>)[member]; await writeTrace(f); await rejectedWithoutWrite(f, "unknown or missing fields"); });
  }
  for (const member of ["requested", "canonical"] as const) {
    for (const invalid of [null, "", 3]) {
      test(`rejects ${field}.${member} ${JSON.stringify(invalid)}`, async () => {
        const f = await fixture(); (f.launch.paths[field] as unknown as Obj)[member] = invalid; await writeTrace(f); await rejectedWithoutWrite(f, "nonempty local absolute path");
      });
    }
  }
  test(`rejects error ${field} even with correct paths`, async () => { const f = await fixture(); f.launch.paths[field].error = "canonicalization failed"; await writeTrace(f); await rejectedWithoutWrite(f, "error must be null"); });
}
for (const field of ["image", "resources", "state", "trace"] as const) {
  test(`rejects mutually matching but wrong ${field}`, async () => {
    const f = await fixture(); f.launch.paths[field] = observed(field === "image" ? path.join(f.extracted, "lhm-bridge.exe") : field === "trace" ? path.join(f.state, "other.jsonl") : f.outside);
    await writeTrace(f); await rejectedWithoutWrite(f, "independently specified path");
  });
  test(`rejects wrong requested ${field} despite correct canonical path`, async () => {
    const f = await fixture(); f.launch.paths[field].requested = f.outside; await writeTrace(f); await rejectedWithoutWrite(f, "requested/canonical");
  });
}
for (const [label, value] of [["repository", (f: Fixture) => f.repository], ["repository ancestor", (f: Fixture) => f.base],
  ["repository child", (f: Fixture) => path.join(f.repository, "metadata")], ["file", (f: Fixture) => traceFile(f)],
  ["nonexistent", (f: Fixture) => path.join(f.base, "missing-cwd")]] as const) {
  test(`rejects observed cwd ${label}, never guesses verifier cwd`, async () => {
    const f = await fixture(); f.launch.paths.cwd = observed(value(f)); await writeTrace(f); await rejectedWithoutWrite(f);
  });
}
for (const [label, change] of [
  ["duplicate launch", (f: Fixture) => f.events.splice(1, 0, f.launch)],
  ["duplicate start", (f: Fixture) => f.events.splice(2, 0, { ...f.events[1]! })],
  ["duplicate stop", (f: Fixture) => f.events.push({ ...f.events[3]! })],
  ["missing launch", (f: Fixture) => f.events.splice(0, 1)],
  ["missing start", (f: Fixture) => f.events.splice(1, 1)],
  ["missing stop", (f: Fixture) => f.events.splice(3, 1)],
  ["start before launch", (f: Fixture) => { [f.events[0], f.events[1]] = [f.events[1]!, f.events[0]!]; }],
  ["sample before start", (f: Fixture) => { [f.events[1], f.events[2]] = [f.events[2]!, f.events[1]!]; }],
  ["sample after stop", (f: Fixture) => f.events.push({ event: "sample", stats: {} })],
  ["unknown event", (f: Fixture) => f.events.splice(2, 0, { event: "something-else" })],
  ["second process", (f: Fixture) => f.events.splice(3, 0, { ...f.events[1]!, pid: 456 })],
  ["old trace", (f: Fixture) => f.events.splice(0, 1)],
] as const) {
  test(`rejects event sequence: ${label}`, async () => { const f = await fixture(); change(f); await writeTrace(f); await rejectedWithoutWrite(f); });
}
for (const invalid of [null, [], "launch-paths", 42, {}, { event: null }, { event: 1 }]) {
  test(`rejects non-object/malformed event ${JSON.stringify(invalid)}`, async () => { const f = await fixture(); await writeTrace(f, [invalid]); await rejectedWithoutWrite(f); });
}
for (const [label, raw] of [["empty", ""], ["blank line", "\n"], ["whitespace line", " \r\n"], ["malformed JSON", "{broken}\n"],
  ["unterminated JSONL", "{}"], ["UTF8 BOM", "\ufeff{}\n"]] as const) {
  test(`rejects trace ${label}`, async () => { const f = await fixture(); await writeFile(traceFile(f), raw); await rejectedWithoutWrite(f); });
}
test("rejects additional empty line after a complete log", async () => { const f = await fixture(); const text = await Bun.file(traceFile(f)).text(); await writeFile(traceFile(f), text + "\n"); await rejectedWithoutWrite(f); });
test("rejects invalid UTF8 instead of accepting replacement characters", async () => { const f = await fixture(); await writeFile(traceFile(f), new Uint8Array([0xff, 10])); await rejectedWithoutWrite(f); });
test("accepts CRLF and standard JSON.parse whitespace semantics", async () => { const f = await fixture(); await writeFile(traceFile(f), f.events.map(event => ` ${JSON.stringify(event)} \r\n`).join("")); expect((await verify(f)).release).toBe("blocked"); });
test("32 MiB constant is exact and oversize trace explicitly rejects without truncation", async () => {
  expect(MAX_TRACE_BYTES).toBe(33_554_432); const f = await fixture(); await writeFile(traceFile(f), "x".repeat(MAX_TRACE_BYTES + 1)); await rejectedWithoutWrite(f, "32 MiB");
});
for (const invalid of ["", "../session.jsonl", "/session.jsonl", "C:/session.jsonl", "logs\\session.jsonl", "logs//session.jsonl", "logs/./session.jsonl",
  "logs/../session.jsonl", "logs/session.jsonl:ads", "logs/CON .jsonl", "logs/CONOUT$.jsonl", "logs/trailing .jsonl ", "logs/control\u0085.jsonl"]) {
  test(`rejects noncanonical trace relative path ${JSON.stringify(invalid)}`, async () => {
    const f = await fixture(), before = await snapshot(f.base); await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, f.state, invalid)).rejects.toThrow("canonical forward-relative"); expect(await snapshot(f.base)).toBe(before);
  });
}
for (const field of ["image", "resources", "state", "cwd", "trace"] as const) {
  for (const mode of ["relative", "dotdot", "trailing separator", "control"] as const) {
    test(`rejects noncanonical observed ${field} ${mode} even when both strings match`, async () => {
      const f = await fixture(), original = f.launch.paths[field].requested!;
      const invalid = mode === "relative" ? "relative" : mode === "dotdot" ? `${path.dirname(original)}${path.sep}..${path.sep}${path.basename(path.dirname(original))}${path.sep}${path.basename(original)}`
        : mode === "trailing separator" ? original + path.sep : original + "\u0000";
      f.launch.paths[field] = observed(invalid); await writeTrace(f); await rejectedWithoutWrite(f, "canonical local absolute path");
    });
  }
}
for (const [label, root] of [["equal payload", (f: Fixture) => f.extracted], ["payload ancestor", (f: Fixture) => f.base],
  ["payload descendant", (f: Fixture) => path.join(f.extracted, "assets")], ["repo", (f: Fixture) => f.repository],
  ["repo descendant", (f: Fixture) => path.join(f.repository, "metadata")], ["relative", () => "state"],
  ["dotdot", (f: Fixture) => `${f.state}${path.sep}..${path.sep}state`], ["trailing separator", (f: Fixture) => f.state + path.sep]] as const) {
  test(`rejects state root ${label}`, async () => {
    const f = await fixture(), before = await snapshot(f.base); await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, root(f), TRACE)).rejects.toThrow(); expect(await snapshot(f.base)).toBe(before);
  });
}
test("rejects payload beneath state even when both are independently outside repo", async () => {
  const f = await fixture(), nested = path.join(f.state, "extract"); await rename(f.extracted, nested);
  await expect(verifyLaunchPaths(f.repository, CANDIDATE, nested, f.state, TRACE)).rejects.toThrow("mutually independent");
});
test("rejects state beneath payload before trace resolution", async () => {
  const f = await fixture(); await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, path.join(f.extracted, "assets"), TRACE)).rejects.toThrow("mutually independent");
});
test("accepts independent roots with repository-like sibling prefixes", async () => {
  const f = await fixture(), state = path.join(f.base, "repo-other"); await rename(f.state, state); f.state = state;
  f.launch.paths.state = observed(state); f.launch.paths.trace = observed(traceFile(f)); await writeTrace(f); expect((await verify(f)).release).toBe("blocked");
});

// Real link creation failures are failures, not catch-and-pass. Windows fixture
// privileges are expected here; unsupported platform-specific cases explicitly skip.
test("rejects real trace hardlink", async () => { const f = await fixture(); await link(traceFile(f), path.join(f.outside, "trace-hardlink.jsonl")); await rejectedWithoutWrite(f, "single-linked regular"); });
test("rejects real trace symlink", async () => { const f = await fixture(), target = path.join(f.outside, "actual-trace.jsonl"); await rename(traceFile(f), target); await symlink(target, traceFile(f), "file"); await rejectedWithoutWrite(f); });
test("rejects trace path replaced by a directory", async () => { const f = await fixture(); await rename(traceFile(f), path.join(f.outside, "actual-trace.jsonl")); await mkdir(traceFile(f)); await rejectedWithoutWrite(f, "regular file"); });
test("rejects real state symlink", async () => {
  const f = await fixture(), alias = path.join(f.base, "state-alias"); await symlink(f.state, alias, "dir");
  await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, alias, TRACE)).rejects.toThrow("redirected");
});
test("rejects state symlink ancestor", async () => {
  const f = await fixture(), alias = path.join(f.base, "ancestor-alias"); await symlink(f.base, alias, "dir");
  await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, path.join(alias, "state"), TRACE)).rejects.toThrow("redirected");
});
test("rejects real cwd symlink even when requested and canonical strings agree", async () => {
  const f = await fixture(), alias = path.join(f.base, "cwd-alias"); await symlink(f.work, alias, "dir"); f.launch.paths.cwd = observed(alias); await writeTrace(f); await rejectedWithoutWrite(f, "redirected");
});
test("rejects real trace parent symlink", async () => {
  const f = await fixture(), target = path.join(f.outside, "actual-logs"); await rename(path.dirname(traceFile(f)), target); await symlink(target, path.join(f.state, "logs"), "dir"); await rejectedWithoutWrite(f);
});
if (process.platform === "win32") {
  for (const field of ["image", "resources", "state", "cwd", "trace"] as const) {
    test(`accepts real Rust local-drive canonical prefix for ${field} only`, async () => {
      const f = await fixture(); f.launch.paths[field].canonical = `\\\\?\\${f.launch.paths[field].canonical}`; await writeTrace(f); expect((await verify(f)).release).toBe("blocked");
    });
    for (const invalid of ["\\\\server\\share\\file", "\\\\?\\UNC\\server\\share\\file", "\\\\.\\C:\\file", "\\\\?\\Volume{synthetic}\\file", "C:relative", "\\root-relative", "C:/slash/path"]) {
      test(`rejects Windows namespace/nonlocal ${field} ${JSON.stringify(invalid)}`, async () => {
        const f = await fixture(); f.launch.paths[field] = observed(invalid); await writeTrace(f); await rejectedWithoutWrite(f, "canonical local absolute path");
      });
    }
  }
  test("rejects Rust namespace in requested path even if canonical resolves to expected", async () => {
    const f = await fixture(); f.launch.paths.image.requested = `\\\\?\\${f.launch.paths.image.requested}`; await writeTrace(f); await rejectedWithoutWrite(f, "canonical local absolute path");
  });
  test("rejects real state junction", async () => {
    const f = await fixture(), alias = path.join(f.base, "state-junction"); await symlink(f.state, alias, "junction"); await expect(verifyLaunchPaths(f.repository, CANDIDATE, f.extracted, alias, TRACE)).rejects.toThrow("redirected");
  });
  test("rejects real cwd junction", async () => {
    const f = await fixture(), alias = path.join(f.base, "cwd-junction"); await symlink(f.work, alias, "junction"); f.launch.paths.cwd = observed(alias); await writeTrace(f); await rejectedWithoutWrite(f, "redirected");
  });
  test("rejects real trace-parent junction", async () => {
    const f = await fixture(), target = path.join(f.outside, "actual-logs"); await rename(path.dirname(traceFile(f)), target); await symlink(target, path.join(f.state, "logs"), "junction"); await rejectedWithoutWrite(f);
  });
} else {
  test.skip("Rust Windows namespace: unsupported non-Windows platform", () => {});
  test.skip("Windows state/cwd/trace-parent junctions: unsupported non-Windows platform", () => {});
}

// Accurate Bun.file overloads preserve the public API; every hook is restored in
// finally. These controlled test-only writes do not imply an adversarial sandbox.
async function rejectReadDrift(f: Fixture, target: string, onRead: number, mutate: () => Promise<void>, message?: string,
  transform?: (raw: ArrayBuffer) => ArrayBuffer, check: () => Promise<unknown> = () => verify(f)): Promise<void> {
  const nativeFile = Bun.file; let reads = 0, mutated = false;
  function observedFile(input: string | URL, options?: BlobPropertyBag): ReturnType<typeof Bun.file>;
  function observedFile(input: ArrayBufferLike | Uint8Array<ArrayBuffer>, options?: BlobPropertyBag): ReturnType<typeof Bun.file>;
  function observedFile(input: number, options?: BlobPropertyBag): ReturnType<typeof Bun.file>;
  function observedFile(input: string | URL | ArrayBufferLike | Uint8Array<ArrayBuffer> | number, options?: BlobPropertyBag): ReturnType<typeof Bun.file> {
    const file = typeof input === "number" ? nativeFile(input, options) : typeof input === "string" || input instanceof URL ? nativeFile(input, options) : nativeFile(input, options);
    if (String(input) === target && ++reads === onRead) return { arrayBuffer: async () => { const raw = await file.arrayBuffer(); await mutate(); mutated = true; return transform ? transform(raw) : raw; } } as ReturnType<typeof Bun.file>;
    return file;
  }
  Bun.file = observedFile;
  try { if (message) await expect(check()).rejects.toThrow(message); else await expect(check()).rejects.toThrow(); }
  finally { Bun.file = nativeFile; }
  expect(mutated).toBe(true);
}
for (const onRead of [1, 2]) {
  test(`rejects trace content drift during raw read ${onRead}`, async () => {
    const f = await fixture(); await rejectReadDrift(f, traceFile(f), onRead, async () => { f.events[3]!.result = "changed"; await writeTrace(f); });
  });
  test(`rejects real state-root redirection during trace read ${onRead}`, async () => {
    const f = await fixture(), target = path.join(f.outside, "moved-state"); await rejectReadDrift(f, traceFile(f), onRead, async () => {
      await rename(f.state, target); await symlink(target, f.state, process.platform === "win32" ? "junction" : "dir");
    }, "redirected");
  });
  test(`rejects real cwd-root redirection during trace read ${onRead}`, async () => {
    const f = await fixture(), target = path.join(f.outside, "moved-cwd"); await rejectReadDrift(f, traceFile(f), onRead, async () => {
      await rename(f.work, target); await symlink(target, f.work, process.platform === "win32" ? "junction" : "dir");
    }, "redirected");
  });
  test(`rejects real extraction-root redirection during trace read ${onRead}`, async () => {
    const f = await fixture(), target = path.join(f.outside, "moved-extract"); await rejectReadDrift(f, traceFile(f), onRead, async () => {
      await rename(f.extracted, target); await symlink(target, f.extracted, process.platform === "win32" ? "junction" : "dir");
    }, onRead === 1 ? "filesystem identity" : "redirected");
  });
}
test("rejects identical-byte trace file replacement, not just hash changes", async () => {
  const f = await fixture(); await rejectReadDrift(f, traceFile(f), 1, async () => {
    const raw = await Bun.file(traceFile(f)).arrayBuffer(); await rename(traceFile(f), path.join(f.outside, "old-trace.jsonl")); await writeFile(traceFile(f), new Uint8Array(raw));
  }, "replaced or changed");
});
test("rejects candidate content drift between the two portable verifications", async () => {
  const f = await fixture(); await rejectReadDrift(f, traceFile(f), 1, () => writeFile(path.join(f.repository, CANDIDATE), JSON.stringify(f.candidate) + " "), "candidate");
});
test("rejects candidate identical-byte replacement between portable passes", async () => {
  const f = await fixture(); await rejectReadDrift(f, traceFile(f), 1, async () => {
    await rename(path.join(f.repository, CANDIDATE), path.join(f.outside, "old-candidate.json")); await writeCandidate(f);
  }, "candidate replaced");
});
test("second portable check rejects changed payload bytes after trace read", async () => {
  const f = await fixture(); await rejectReadDrift(f, traceFile(f), 1, () => writeFile(path.join(f.extracted, "app.exe"), "x".repeat(f.candidate.payload[0]!.bytes)), "hash mismatch");
});
test("second portable check rejects a newly introduced payload file", async () => {
  const f = await fixture(); await rejectReadDrift(f, traceFile(f), 1, () => writeFile(path.join(f.extracted, "extra.dll"), "synthetic extra"), "extra extraction file");
});
test("second trace pass catches a newly created hardlink", async () => {
  const f = await fixture(); await rejectReadDrift(f, path.join(f.extracted, "app.exe"), 3, () => link(traceFile(f), path.join(f.outside, "new-hardlink.jsonl")), "single-linked regular");
});
test("second state identity check rejects an ordinary new state root while preserving the trace inode", async () => {
  const f = await fixture(); await rejectReadDrift(f, path.join(f.extracted, "app.exe"), 3, async () => {
    const old = path.join(f.outside, "old-state"); await rename(f.state, old); await mkdir(f.state);
    await rename(path.join(old, "logs"), path.join(f.state, "logs"));
  }, "stateRoot replaced");
});
test("second cwd identity check rejects an ordinary empty root replacement", async () => {
  const f = await fixture(); await rejectReadDrift(f, path.join(f.extracted, "app.exe"), 3, async () => {
    await rename(f.work, path.join(f.outside, "old-cwd")); await mkdir(f.work);
  }, "cwd replaced");
});
for (const onRead of [1, 3]) {
  test(`extraction inode replacement with unchanged synthetic payload during portable read ${onRead} is rejected`, async () => {
    const f = await fixture(); await rejectReadDrift(f, path.join(f.extracted, "app.exe"), onRead, async () => {
      await rename(f.extracted, path.join(f.outside, "old-extract")); await mkdir(f.extracted);
      for (const item of f.candidate.payload) {
        const suffix = item.path.slice(ASSEMBLED.length + 1), file = path.join(f.extracted, ...suffix.split("/"));
        await mkdir(path.dirname(file), { recursive: true }); await writeFile(file, `synthetic placeholder only: ${suffix}`);
      }
    }, "extractionRoot replaced");
  });
}
test("repository inode replacement preserving candidate inode is rejected", async () => {
  const f = await fixture(); await rejectReadDrift(f, traceFile(f), 1, async () => {
    const old = path.join(f.outside, "old-repo"); await rename(f.repository, old); await mkdir(f.repository);
    await rename(path.join(old, "metadata"), path.join(f.repository, "metadata"));
  }, "repositoryRoot replaced");
});

for (const onRead of [1, 2]) {
  test(`raw SHA-256 detects same-length synthetic trace read disagreement ${onRead}, without filesystem writes`, async () => {
    const f = await fixture(), before = await snapshot(f.base);
    await rejectReadDrift(f, traceFile(f), onRead, async () => {}, "trace raw SHA-256", raw => {
      const text = new TextDecoder().decode(raw).replace('"result":null', '"result":"xx"');
      const bytes = new TextEncoder().encode(text); expect(bytes.byteLength).toBe(raw.byteLength); return bytes.buffer;
    });
    expect(await snapshot(f.base)).toBe(before);
  });
}
test("raw-read oversize is rejected even if prior lstat was smaller, no truncation", async () => {
  const f = await fixture(); await rejectReadDrift(f, traceFile(f), 1, async () => {}, "32 MiB", () => new ArrayBuffer(MAX_TRACE_BYTES + 1));
});
test("a complete synthetic trace exactly 32 MiB is accepted without truncation", async () => {
  const f = await fixture(); (f.events[2]!.stats as Obj).padding = "";
  const baseline = new TextEncoder().encode(f.events.map(event => JSON.stringify(event)).join("\n") + "\n").byteLength;
  (f.events[2]!.stats as Obj).padding = "x".repeat(MAX_TRACE_BYTES - baseline); await writeTrace(f);
  expect((await lstat(traceFile(f))).size).toBe(MAX_TRACE_BYTES); const before = await snapshot(f.base);
  const result = await verify(f); expect(result.traceBytes).toBe(MAX_TRACE_BYTES); expect(result.release).toBe("blocked"); expect(await snapshot(f.base)).toBe(before);
});
test("standard JSON.parse duplicate-key semantics are not advertised as duplicate-key authentication", async () => {
  const f = await fixture(), text = await Bun.file(traceFile(f)).text();
  await writeFile(traceFile(f), text.replace('"schemaVersion":1', '"schemaVersion":999,"schemaVersion":1'));
  expect((await verify(f)).release).toBe("blocked");
});

// Reuse only the synthetic payload. The existing trace directory is a negative control.
async function prelaunchFixture() {
  const f = await fixture();
  const pin = sha256(await Bun.file(path.join(f.repository, CANDIDATE)).arrayBuffer());
  const args: Parameters<typeof verifyPrelaunch> = [f.repository, CANDIDATE, f.extracted, f.outside, f.work, pin];
  return { f, args, pin };
}
test("prelaunch records both empty roots and exact filesystem identities without writes", async () => {
  const { f, args, pin } = await prelaunchFixture(), before = await snapshot(f.base);
  const result = await verifyPrelaunch(...args);
  expect(result).toMatchObject({ status: "prelaunch-snapshot", release: "blocked", candidateSha256: pin,
    files: f.candidate.payload.length, extractionRoot: f.extracted, stateRoot: f.outside, workingDirectory: f.work,
    stateEntries: 0, workingDirectoryEntries: 0 });
  for (const [key, root] of [["extraction", f.extracted], ["state", f.outside], ["cwd", f.work]] as const) {
    expect(result.directories[key]).toEqual(launchPathStamp(await lstat(root, { bigint: true })));
  }
  expect(await snapshot(f.base)).toBe(before);
});
for (const [label, index, value, message] of [
  ["missing pin", 5, () => "", "SHA-256 is required"],
  ["wrong pin", 5, () => "0".repeat(64), "does not match"],
  ["malformed pin", 5, () => "xyz", "64-hex"],
  ["existing trace", 3, (f: Fixture) => f.state, "stateRoot must be empty"],
  ["missing state", 3, (f: Fixture) => path.join(f.base, "missing"), "ENOENT"],
  ["state under repo", 3, (f: Fixture) => path.join(f.repository, "metadata"), "independent"],
  ["state under extraction", 3, (f: Fixture) => path.join(f.extracted, "tools"), "mutually independent"],
  ["cwd equals state", 4, (f: Fixture) => f.outside, "mutually independent"],
  ["cwd equals extraction", 4, (f: Fixture) => f.extracted, "mutually independent"],
  ["cwd equals repo", 4, (f: Fixture) => f.repository, "independent"],
  ["relative cwd", 4, () => "work", "absolute path"],
] as const) {
  test(`prelaunch rejects ${label} without writes`, async () => {
    const { f, args } = await prelaunchFixture(), before = await snapshot(f.base);
    args[index] = value(f);
    await expect(verifyPrelaunch(...args)).rejects.toThrow(message);
    expect(await snapshot(f.base)).toBe(before);
  });
}
for (const [index, key, label] of [[3, "state", "stateRoot"], [4, "cwd", "workingDirectory"]] as const) {
  test(`prelaunch rejects redirected ${key}`, async () => {
    const { f, args } = await prelaunchFixture(), alias = path.join(f.base, "alias");
    await symlink(args[index], alias, process.platform === "win32" ? "junction" : "dir");
    args[index] = alias;
    await expect(verifyPrelaunch(...args)).rejects.toThrow("redirected");
  });
  test(`prelaunch detects new ${key} entry during payload verification`, async () => {
    const { f, args } = await prelaunchFixture();
    await rejectReadDrift(f, path.join(f.extracted, "app.exe"), 2, async () => {
      await writeFile(path.join(args[index], ".existing"), "synthetic");
    }, `${label} must be empty`, undefined, () => verifyPrelaunch(...args));
  });
  test(`prelaunch detects empty ${key} directory replacement`, async () => {
    const { f, args } = await prelaunchFixture();
    await rejectReadDrift(f, path.join(f.extracted, "app.exe"), 1, async () => {
      await rename(args[index], path.join(f.base, "old-empty")); await mkdir(args[index]);
    }, `${key} replaced`, undefined, () => verifyPrelaunch(...args));
  });
}
test("prelaunch CLI requires a pin, never reports acceptance or exposes existing entries", async () => {
  const { f, args, pin } = await prelaunchFixture();
  const script = path.resolve(import.meta.dir, "..", "verify-prelaunch.ts");
  const run = (...values: string[]) => Bun.spawnSync([process.execPath, script, ...values],
    { cwd: f.cliCwd, stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: 30_000 });
  const before = await snapshot(f.base), result = run(...args);
  expect(result.exitCode).toBe(0); expect(result.stderr.toString()).toBe("");
  expect(JSON.parse(result.stdout.toString())).toMatchObject({ status: "prelaunch-snapshot", release: "blocked", candidateSha256: pin });
  for (const bad of [args.slice(0, 5), [...args, "extra"]]) {
    const rejected = run(...bad);
    expect(rejected.exitCode).toBe(1); expect(rejected.stdout.toString()).toBe("");
    expect(JSON.parse(rejected.stderr.toString()).reason).toContain("usage:");
  }
  expect(await snapshot(f.base)).toBe(before);
  await mkdir(path.join(f.work, "private-empty-directory"));
  const occupied = run(...args);
  expect(occupied.exitCode).toBe(1); expect(occupied.stdout.toString()).toBe("");
  expect(JSON.parse(occupied.stderr.toString())).toEqual({ status: "blocked", release: "blocked", reason: "workingDirectory must be empty before launch" });
});

const SESSION_SNAPSHOT = "metadata/prelaunch.json";
async function sessionFixture() {
  const { f, args: prelaunchArgs, pin } = await prelaunchFixture();
  const record = await verifyPrelaunch(...prelaunchArgs);
  f.state = f.outside;
  f.launch.paths.state = observed(f.state);
  f.launch.paths.trace = observed(traceFile(f));
  f.launch.recordedAtUnixMs = Date.parse(record.finishedAt);
  await mkdir(path.dirname(traceFile(f)));
  await writeTrace(f);
  const file = path.join(f.repository, SESSION_SNAPSHOT);
  const args: Parameters<typeof verifyLaunchSession> = [f.repository, CANDIDATE, f.extracted, f.state, TRACE, SESSION_SNAPSHOT, pin, "", ""];
  async function save(raw = `${JSON.stringify(record)}\n`) {
    await writeFile(file, raw);
    args[7] = sha256(await Bun.file(file).arrayBuffer());
  }
  async function sealTrace() { args[8] = sha256(await Bun.file(traceFile(f)).arrayBuffer()); }
  await save(); await sealTrace();
  return { f, file, args, record, save, sealTrace };
}
type SessionFixture = Awaited<ReturnType<typeof sessionFixture>>;
test("session joins a real prelaunch snapshot to synthetic GUI JSONL without writes", async () => {
  const { f, args, record, file } = await sessionFixture(), before = await snapshot(f.base);
  const result = await verifyLaunchSession(...args);
  expect(result).toMatchObject({ status: "snapshot-trace-consistent", release: "blocked", candidateSha256: args[6],
    snapshotSha256: args[7], traceSha256: args[8], snapshotPath: file, snapshotBytes: (await lstat(file)).size,
    snapshotFinishedAtUnixMs: Date.parse(record.finishedAt), recordedAtUnixMs: f.launch.recordedAtUnixMs, files: record.files });
  expect(await snapshot(f.base)).toBe(before);
});
for (const [label, modify, reason] of [
  ["wrong candidate pin", (s: SessionFixture) => { s.args[6] = "0".repeat(64); }, "snapshot candidate SHA-256 mismatch"],
  ["wrong snapshot pin", (s: SessionFixture) => { s.args[7] = "0".repeat(64); }, "snapshot SHA-256 mismatch"],
  ["wrong trace pin", (s: SessionFixture) => { s.args[8] = "0".repeat(64); }, "trace SHA-256 mismatch"],
  ["malformed pin", (s: SessionFixture) => { s.args[7] += "\n"; }, "64-hex SHA-256"],
  ["snapshot path traversal", (s: SessionFixture) => { s.args[5] = "../prelaunch.json"; }, "canonical forward-relative path"],
  ["hardlinked snapshot", (s: SessionFixture) => link(s.file, path.join(s.f.base, "alias.json")), "single-linked regular file"],
  ["oversized snapshot", (s: SessionFixture) => s.save("x".repeat(256 * 1024 + 1)), "exceeds 262144 bytes"],
  ["duplicate snapshot key", (s: SessionFixture) => s.save(JSON.stringify(s.record).replace('{"status":', '{"status":"other","status":')), "single compact snapshot"],
  ["pretty-printed snapshot", (s: SessionFixture) => s.save(JSON.stringify(s.record, null, 2)), "single compact snapshot"],
  ["nonempty state claim", (s: SessionFixture) => s.save(JSON.stringify({ ...s.record, stateEntries: 1 })), "must report empty state and cwd"],
  ["wrong file count", (s: SessionFixture) => s.save(JSON.stringify({ ...s.record, files: s.record.files + 1 })), "file count mismatch"],
  ["wrong selected path", (s: SessionFixture) => s.save(JSON.stringify({ ...s.record, workingDirectory: s.f.cliCwd })), "snapshot cwd path mismatch"],
  ["trace predating snapshot", async (s: SessionFixture) => {
    s.f.launch.recordedAtUnixMs--; await writeTrace(s.f); await s.sealTrace();
  }, "launch time inconsistent with snapshot"],
  ["reversed snapshot interval", (s: SessionFixture) => s.save(JSON.stringify({ ...s.record, startedAt: new Date(Date.parse(s.record.finishedAt) + 1).toISOString() })), "invalid snapshot time order"],
  ["numeric directory identity", (s: SessionFixture) => s.save(JSON.stringify({ ...s.record,
    directories: { ...s.record.directories, state: { ...s.record.directories.state, ino: Number(s.record.directories.state.ino) } } })), "snapshot state directory identity mismatch"],
] as const) {
  test(`session rejects ${label} without writes`, async () => {
    const s = await sessionFixture(); await modify(s);
    const before = await snapshot(s.f.base);
    await expect(verifyLaunchSession(...s.args)).rejects.toThrow(reason);
    expect(await snapshot(s.f.base)).toBe(before);
  });
}
for (const [key, field] of [["state", "state"], ["cwd", "work"], ["extraction", "extracted"]] as const) {
  test(`session rejects a replaced ${key} directory at the exact same path`, async () => {
    const s = await sessionFixture(), root = s.f[field], old = path.join(s.f.base, "old-root");
    await rename(root, old); await mkdir(root);
    if (key === "state") { await mkdir(path.dirname(traceFile(s.f))); await writeTrace(s.f); }
    if (key === "extraction") {
      // Preserve every synthetic payload entry, changing only the root identity.
      for (const name of await readdir(old)) await rename(path.join(old, name), path.join(root, name));
    }
    expect((await verify(s.f)).status).toBe("path-binding-consistent");
    const before = await snapshot(s.f.base);
    await expect(verifyLaunchSession(...s.args)).rejects.toThrow(`snapshot ${key} directory identity mismatch`);
    expect(await snapshot(s.f.base)).toBe(before);
  });
}
test("session rechecks snapshot bytes after the launch path check", async () => {
  const s = await sessionFixture();
  await rejectReadDrift(s.f, traceFile(s.f), 1, () => writeFile(s.file, `${JSON.stringify(s.record)}\r\n`),
    "snapshot changed during verification", undefined, () => verifyLaunchSession(...s.args));
});
test("session rejects different candidate bytes despite identical payload and JSON fields", async () => {
  const s = await sessionFixture();
  await writeFile(path.join(s.f.repository, CANDIDATE), JSON.stringify(s.f.candidate) + "\n");
  expect((await verify(s.f)).status).toBe("path-binding-consistent");
  await expect(verifyLaunchSession(...s.args)).rejects.toThrow("candidate SHA-256 does not match");
});
test("session preserves collector errors with a later trace and a CRLF snapshot", async () => {
  const s = await sessionFixture();
  await s.save(JSON.stringify(s.record) + "\r\n");
  s.f.launch.recordedAtUnixMs = Date.now();
  s.f.events[3]!.result = "synthetic failure"; s.f.events[3]!.cleanup_error = "synthetic cleanup failure";
  await writeTrace(s.f); await s.sealTrace();
  expect(await verifyLaunchSession(...s.args)).toMatchObject({ release: "blocked",
    collector: { result: "synthetic failure", cleanupError: "synthetic cleanup failure" } });
});
test("session CLI requires all pins and writes only one result line", async () => {
  const s = await sessionFixture(), script = path.resolve(import.meta.dir, "..", "verify-launch-session.ts");
  const run = (args: string[]) => Bun.spawnSync([process.execPath, script, ...args],
    { cwd: s.f.cliCwd, stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: 30_000 });
  const before = await snapshot(s.f.base), ok = run(s.args), blocked = run(s.args.slice(0, -1));
  expect(ok.exitCode).toBe(0); expect(ok.stderr.toString()).toBe("");
  expect(JSON.parse(ok.stdout.toString())).toMatchObject({ status: "snapshot-trace-consistent", release: "blocked" });
  expect(blocked.exitCode).toBe(1); expect(blocked.stdout.toString()).toBe("");
  expect(JSON.parse(blocked.stderr.toString())).toMatchObject({ status: "blocked", release: "blocked" });
  expect(await snapshot(s.f.base)).toBe(before);
});

const CLI = path.resolve(import.meta.dir, "..", "verify-launch-paths.ts");
function cli(f: Fixture, args: string[]) {
  return Bun.spawnSync([process.execPath, CLI, ...args], { cwd: f.cliCwd, stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: 30_000 });
}
test("CLI from unrelated cwd emits only successful JSON, uses observed cwd, and writes nothing", async () => {
  const f = await fixture(), before = await snapshot(f.base), result = cli(f, [f.repository, CANDIDATE, f.extracted, f.state, TRACE]);
  expect(result.exitCode).toBe(0); expect(result.exitedDueToTimeout).toBe(false); expect(result.stderr.toString()).toBe("");
  const parsed = JSON.parse(result.stdout.toString()); expect(parsed).toEqual(await verify(f)); expect(parsed.workingDirectory).toBe(f.work); expect(await snapshot(f.base)).toBe(before);
});
for (const args of [[], ["root"], ["root", "candidate"], ["root", "candidate", "extraction"], ["root", "candidate", "extraction", "state"], ["root", "candidate", "extraction", "state", "trace", "extra"]]) {
  test(`CLI ${args.length} arguments gives only JSON stderr and exit1, no writes`, async () => {
    const f = await fixture(), before = await snapshot(f.base), result = cli(f, args); expect(result.exitCode).toBe(1); expect(result.stdout.toString()).toBe("");
    expect(JSON.parse(result.stderr.toString())).toMatchObject({ status: "blocked", release: "blocked" }); expect(await snapshot(f.base)).toBe(before);
  });
}
test("CLI invalid trace gives only JSON stderr and exit1 without files or reports", async () => {
  const f = await fixture(); await writeFile(traceFile(f), "malformed\n"); const before = await snapshot(f.base), result = cli(f, [f.repository, CANDIDATE, f.extracted, f.state, TRACE]);
  expect(result.exitCode).toBe(1); expect(result.stdout.toString()).toBe(""); expect(JSON.parse(result.stderr.toString())).toMatchObject({ status: "blocked", release: "blocked" }); expect(await snapshot(f.base)).toBe(before);
});
