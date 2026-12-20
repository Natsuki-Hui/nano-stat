import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { mkdtemp, writeFile, mkdir, symlink, link, realpath, lstat, rename, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { reviewPaths } from "./net10-review-fixture.ts";
import { REQUIRED_CASES, REQUIRED_PAYLOAD_FILES, readFileSystemMetadata, sameFileSystemIdentity, sha256, validateBinding,
  verifyFileSystemIdentity, verifyIdentities, verifyPayloadClosure, verifyRunIsolation, validateTrackedInputs, verifyEvidence,
  type FileSystemMetadata, type FileSystemMetadataReader } from "../evidence.ts";
import { NET10_NOTICES } from "../lib/net10-bridge.ts";

// Synthetic structures only: these are NOT reports of UI, games, sensors, or licenses.
const HASH = "a".repeat(64);
const metadata: FileSystemMetadata = { dev: 7n, ino: 2n ** 53n + 3n, kind: "file", birthtimeNs: 1_700_000_000_000_000_000n };

test("pure exact metadata identity keeps adjacent inodes above 2^53 distinct", () => {
  const adjacent = { ...metadata, ino: metadata.ino + 1n };
  expect(Number(adjacent.ino)).toBe(Number(metadata.ino)); // Deliberately lossy Number would collide.
  expect(sameFileSystemIdentity(metadata, { ...metadata }, "file")).toBe(true);
  expect(sameFileSystemIdentity(metadata, adjacent, "file")).toBe(false);
  expect(sameFileSystemIdentity({ ...metadata, birthtimeNs: undefined }, { ...metadata, birthtimeNs: undefined }, "file")).toBe(true);
});
for (const field of ["dev", "ino"] as const) {
  for (const invalid of [0n, -1n, undefined, null, 7, "7"]) {
    test(`pure metadata rejects ${field} ${String(invalid)} (${typeof invalid}) on either endpoint`, () => {
      const invalidMetadata = { ...metadata, [field]: invalid };
      expect(sameFileSystemIdentity(invalidMetadata, metadata, "file")).toBe(false);
      expect(sameFileSystemIdentity(metadata, invalidMetadata, "file")).toBe(false);
      expect(sameFileSystemIdentity(invalidMetadata, invalidMetadata, "file")).toBe(false);
    });
  }
}
for (const invalid of [undefined, null, [], "metadata", 7, {}]) {
  test(`pure metadata rejects unknown snapshot ${String(invalid)}`, () => {
    expect(sameFileSystemIdentity(invalid, metadata, "file")).toBe(false);
    expect(sameFileSystemIdentity(metadata, invalid, "file")).toBe(false);
  });
}
for (const kind of [undefined, "directory", "symlink", "other", 7]) {
  test(`pure metadata rejects wrong file entry kind ${String(kind)}`, () => {
    expect(sameFileSystemIdentity({ ...metadata, kind }, metadata, "file")).toBe(false);
    expect(sameFileSystemIdentity(metadata, { ...metadata, kind }, "file")).toBe(false);
  });
}
test("pure metadata requires directory kind on both endpoints and rejects generation drift", () => {
  const directory = { ...metadata, kind: "directory" };
  expect(sameFileSystemIdentity(directory, { ...directory }, "directory")).toBe(true);
  expect(sameFileSystemIdentity(metadata, metadata, "directory")).toBe(false);
  expect(sameFileSystemIdentity(directory, metadata, "directory")).toBe(false);
  expect(sameFileSystemIdentity(metadata, directory, "directory")).toBe(false);
  expect(sameFileSystemIdentity(metadata, { ...metadata, dev: metadata.dev + 1n }, "file")).toBe(false);
  expect(sameFileSystemIdentity(metadata, { ...metadata, birthtimeNs: metadata.birthtimeNs! + 1n }, "file")).toBe(false);
  for (const birthtimeNs of [undefined, null, "1", 1, -1n]) {
    expect(sameFileSystemIdentity(metadata, { ...metadata, birthtimeNs }, "file")).toBe(false);
  }
});
test("pure synthetic case-sensitive ASCII aliases cannot match different identities (no live Windows flag probe)", () => {
  const upper = { ...metadata, path: "C:\\synthetic\\K\\app.exe" };
  const lower = { ...metadata, path: "C:\\synthetic\\k\\app.exe", ino: metadata.ino + 1n };
  expect(upper.path.toLowerCase()).toBe(lower.path.toLowerCase());
  expect(sameFileSystemIdentity(upper, lower, "file")).toBe(false);
});

test("independent bigint lstat binds real temp files/directories and rejects two distinct real paths/types", async () => {
  const root = await realpath(await mkdtemp(join(tmpdir(), "nanostat-metadata-identity-")));
  const a = join(root, "a.txt"), b = join(root, "b.txt"), directory = join(root, "directory");
  await writeFile(a, "same synthetic bytes"); await writeFile(b, "same synthetic bytes"); await mkdir(directory);
  const fileIdentity = await verifyFileSystemIdentity(a, a, "file", "synthetic file");
  expect(typeof fileIdentity.dev).toBe("bigint"); expect(typeof fileIdentity.ino).toBe("bigint");
  expect(sameFileSystemIdentity(fileIdentity, await readFileSystemMetadata(a), "file")).toBe(true);
  await verifyFileSystemIdentity(directory, directory, "directory", "synthetic directory");
  await expect(verifyFileSystemIdentity(a, b, "file", "distinct real files")).rejects.toThrow("filesystem identity");
  await expect(verifyFileSystemIdentity(root, directory, "directory", "distinct real directories")).rejects.toThrow("filesystem identity");
  await expect(verifyFileSystemIdentity(directory, directory, "file", "wrong file kind")).rejects.toThrow("wrong type");
  await expect(verifyFileSystemIdentity(a, a, "directory", "wrong directory kind")).rejects.toThrow("wrong type");
  const alias = join(root, "alias.txt"); await symlink(a, alias, "file");
  await expect(verifyFileSystemIdentity(alias, a, "file", "linked endpoint")).rejects.toThrow("linked");
});
const stateCases = [
  ["settings-roundtrip", "settings.json", '{"style_version":4,"opacity":70}\n'],
  ["theme-three-modes", "ui-preferences.json", '{"theme":"dark"}\n'],
] as const;
function fixture() {
  const root = resolve("synthetic-candidate");
  const runId = "synthetic-run-0001";
  const identity = (path: string) => ({ path, sha256: HASH, bytes: 1 });
  const inputs = [
    "native-prototype/Cargo.toml", "native-prototype/Cargo.lock", "native-prototype/build.rs",
    "native-prototype/build-support.rs", "native-prototype/windows_resources.rs",
    "native-prototype/resource_root_check.rs", "native/app/lhm-bridge/Program.cs",
    "native/app/lhm-bridge/lhm-bridge.csproj", "native/app/lhm-bridge/packages.lock.json",
    "native-prototype/licenses/bridge-materials/SOURCES.json",
    "native-prototype/licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt",
    "package.json", "bun.lock", "tools/evidence.ts", "tools/verify-assets.ts", "tools/lib/paths.ts", "tools/lib/launch-trace.ts",
  ].map(identity);
  const payload = [
    { ...identity("candidate/app.exe"), role: "app" },
    { ...identity("candidate/lhm-bridge.exe"), role: "bridge" },
    { ...identity("candidate/tools/PresentMon-2.6.0-x64.exe"), role: "presentmon" },
    ...REQUIRED_PAYLOAD_FILES.map(file => ({ ...identity(`candidate/${file}`), role: "notice" })),
  ];
  const tools = { rustc: "fixture", cargo: "fixture", bun: Bun.version, dotnet: "fixture", powershell: "fixture", windowsSdk: "fixture" };
  const now = Date.now();
  const candidate = { schemaVersion: 1, policyVersion: 2, source: { revision: "b".repeat(40), clean: true, inputs }, payload, tools, frozenAt: new Date(now - 3000).toISOString() };
  const report = {
    schemaVersion: 1, policyVersion: 2, candidateSha256: HASH, runId,
    startedAt: new Date(now - 2000).toISOString(), completedAt: new Date(now - 1000).toISOString(),
    tools: { ...tools }, observedPayload: payload.map(({ role: _role, ...file }) => ({ ...file })),
    launch: { pid: 123, elevated: true, image: resolve(root, "candidate/app.exe"), resourceRoot: resolve(root, "candidate"),
      stateDir: `native-prototype/.runtime/${runId}/fixture/state`, tracePath: `native-prototype/.runtime/${runId}/fixture/launch-01/samples.jsonl` },
    environment: { os: "synthetic Windows", osBuild: "fixture", sessionId: 1, gpus: ["fixture"], games: ["fixture"], displays: [
      { id: "A", width: 1920, height: 1080, dpiX: 96, dpiY: 96 },
      { id: "B", width: 3840, height: 2160, dpiX: 144, dpiY: 144 },
    ] },
    cases: REQUIRED_CASES.map(id => ({ id: String(id), status: String("passed"), notes: "Synthetic validator test, never a real acceptance result", artifacts: [identity(`native-prototype/.runtime/${runId}/${id}.txt`)] })),
    cleanup: { appExited: true, bridgeExited: true, presentmonExited: true, etwQuerySucceeded: true, etwQueryComplete: true, remainingOwnedEtw: [] as string[], unknownOwnedEtw: [] as string[], cleanupErrors: [] as string[] },
  };
  for (const [id, name] of stateCases) {
    report.cases.find(item => item.id === id)!.artifacts.push(identity(`${report.launch.stateDir}/${name}`));
  }
  for (const id of ["hardware-live-and-missing", "shutdown-cleanup"]) {
    report.cases.find(item => item.id === id)!.artifacts.push(identity(report.launch.tracePath));
  }
  return { candidate, report };
}

// Git mutating commands are restricted to this newly-created system-temp fixture.
// All EXEs are text files: neither verifyEvidence nor these tests launch them.
function fixtureGit(root: string, args: string[]): string {
  const result = Bun.spawnSync([
    "git", "--no-optional-locks", "-c", "core.hooksPath=/dev/null",
    "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false",
    "-c", "commit.gpgSign=false", "-c", "user.name=NanoStat synthetic fixture",
    "-c", "user.email=synthetic@example.invalid", "-C", root, ...args,
  ], { stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: 15_000 });
  expect(result.exitedDueToTimeout).not.toBe(true);
  if (result.exitCode !== 0) throw new Error(`fixture git failed: ${result.stderr?.toString()}`);
  return result.stdout!.toString().trim();
}
async function fullEvidenceFixture() {
  const root = await realpath(await mkdtemp(join(tmpdir(), "nanostat-evidence-git-")));
  const { candidate, report } = fixture();
  const assembled = "native-prototype/.runtime/K";
  async function materialize(path: string, contents: string) {
    await mkdir(dirname(join(root, path)), { recursive: true });
    await writeFile(join(root, path), contents);
    const bytes = await Bun.file(join(root, path)).arrayBuffer();
    return { path, sha256: sha256(bytes), bytes: bytes.byteLength };
  }
  candidate.source.inputs = await Promise.all(candidate.source.inputs.map(file => materialize(file.path, `Synthetic source: ${file.path}\n`)));
  candidate.source.inputs.push(await materialize(".gitignore", "native-prototype/.runtime/\n"));
  fixtureGit(root, ["init", "--quiet"]);
  fixtureGit(root, ["add", "--", ...candidate.source.inputs.map(file => file.path)]);
  fixtureGit(root, ["commit", "--quiet", "-m", "Synthetic evidence fixture, not a product build"]);
  candidate.source.revision = fixtureGit(root, ["rev-parse", "HEAD"]);
  candidate.payload = await Promise.all(candidate.payload.map(async file => ({
    ...await materialize(file.path.replace(/^candidate\//, `${assembled}/`), `Synthetic candidate bytes, not executable: ${file.path}\n`), role: file.role,
  })));
  report.observedPayload = candidate.payload.map(({ role: _role, ...file }) => ({ ...file }));
  report.launch.image = join(root, assembled, "app.exe");
  report.launch.resourceRoot = join(root, assembled);
  const observation = (path: string) => ({ requested: path, canonical: path, error: null });
  const trace = {
    launch: { event: "launch-paths", schemaVersion: 1, pid: report.launch.pid, recordedAtUnixMs: Date.parse(report.startedAt),
      paths: { image: observation(report.launch.image), resources: observation(report.launch.resourceRoot),
        state: observation(join(root, report.launch.stateDir)), trace: observation(join(root, report.launch.tracePath)), cwd: observation(root) } },
    start: { event: "collector-start", pid: report.launch.pid, elevated: true, bridge_started: true, presentmon_configured: true, notices: [] },
    samples: [report.startedAt, report.completedAt].map((stamp, index) => ({ event: "sample", stats: {
      timestamp: Date.parse(stamp), run_time_seconds: index, cpu_usage: 15, gpu_usage: null, memory_usage: 40,
    } })),
    stop: { event: "collector-stop", result: null as string | null, cleanup_error: null as string | null },
  };
  const jsonl = () => [trace.launch, trace.start, ...trace.samples, trace.stop].map(event => JSON.stringify(event) + "\n").join("");
  const traceFile = await materialize(report.launch.tracePath, jsonl());
  for (const item of report.cases) {
    item.artifacts = await Promise.all(item.artifacts.map(file => {
      if (file.path === report.launch.tracePath) return { ...traceFile };
      const state = stateCases.find(([, name]) => file.path === `${report.launch.stateDir}/${name}`);
      return materialize(file.path, state?.[2] ?? `Synthetic case artifact: ${item.id}\n`);
    }));
  }
  const candidatePath = "native-prototype/.runtime/candidate.json";
  const reportPath = `native-prototype/.runtime/${report.runId}/report.json`;
  await materialize(candidatePath, JSON.stringify(candidate));
  report.candidateSha256 = sha256(await Bun.file(join(root, candidatePath)).arrayBuffer());
  async function writeReport() {
    await materialize(reportPath, JSON.stringify(report));
    expect(fixtureGit(root, ["status", "--porcelain=v1", "--untracked-files=all"])).toBe("");
  }
  await writeReport();
  // This exercises payload closure, isolated run files, real Git inputs and bytes.
  expect((await verifyEvidence(root, candidatePath, reportPath)).status).toBe("passed");
  async function rebindTrace(contents = jsonl()) {
    const updated = await materialize(report.launch.tracePath, contents);
    for (const item of report.cases) {
      for (const file of item.artifacts) if (file.path === updated.path) Object.assign(file, updated);
    }
    await writeReport();
  }
  return { root, report, candidatePath, reportPath, writeReport, materialize, trace, rebindTrace };
}

test("full evidence accepts an exact synthetic Git candidate without running an EXE", async () => {
  const f = await fullEvidenceFixture();
  expect((await verifyEvidence(f.root, f.candidatePath, f.reportPath)).runId).toBe(f.report.runId);
}, 30_000);

test("primary trace must be a bounded shutdown-cleanup artifact, not just a report field", () => {
  const { candidate, report } = fixture();
  const item = report.cases.find(entry => entry.id === "shutdown-cleanup")!;
  const trace = item.artifacts.pop()!;
  report.cases[0]!.artifacts.push(trace);
  expect(() => validateBinding(candidate, report, HASH)).toThrow("shutdown-cleanup requires");
  item.artifacts.push(trace);
  trace.bytes = 32 * 1024 * 1024 + 1;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("32 MiB");
  trace.bytes = 1;
  for (const [, name] of stateCases) {
    trace.path = report.launch.tracePath = `${report.launch.stateDir}/${name}`;
    expect(() => validateBinding(candidate, report, HASH)).toThrow("cannot replace a required state file");
  }
  report.launch.tracePath = "";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("launch.tracePath");
});

test("hardware case must reference the identical primary trace as shutdown", () => {
  const { candidate, report } = fixture();
  const item = report.cases.find(entry => entry.id === "hardware-live-and-missing")!;
  const trace = item.artifacts.pop()!;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("hardware-live-and-missing requires");
  item.artifacts.push({ ...trace, path: trace.path.replace("launch-01", "launch-02") });
  expect(() => validateBinding(candidate, report, HASH)).toThrow("hardware-live-and-missing requires");
  item.artifacts[1] = { ...trace, bytes: trace.bytes + 1 };
  expect(() => validateBinding(candidate, report, HASH)).toThrow("conflicting file identity");
});

test("hardware case rejects zero or one sample even after rehashing", async () => {
  const f = await fullEvidenceFixture();
  const original = f.trace.samples;
  for (const count of [0, 1]) {
    f.trace.samples = original.slice(0, count);
    await f.rebindTrace();
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath)).rejects.toThrow("at least two samples");
  }
}, 30_000);

test("hardware case checks every sample clock and usage field after rehashing", async () => {
  const f = await fullEvidenceFixture();
  const first = f.trace.samples[0]!, last = f.trace.samples[1]!;
  const start = first.stats.timestamp;
  const verify = () => verifyEvidence(f.root, f.candidatePath, f.reportPath);
  for (const [index, patch, message] of [
    [0, { timestamp: start - 1 }, "sample outside"], [1, { timestamp: last.stats.timestamp + 1 }, "sample outside"],
    [1, { timestamp: start }, "strictly increasing"], [0, { timestamp: String(start) }, "stats.timestamp"],
    [1, { run_time_seconds: -1 }, "run_time_seconds"], [0, { run_time_seconds: 2 }, "run_time_seconds"],
    [1, { cpu_usage: "--" }, "cpu_usage"], [0, { gpu_usage: undefined }, "gpu_usage"],
    [1, { memory_usage: false }, "memory_usage"],
  ] as const) {
    f.trace.samples = [first, last];
    const event = f.trace.samples[index]!;
    f.trace.samples[index] = { ...event, stats: Object.assign({}, event.stats, patch) };
    await f.rebindTrace();
    await expect(verify()).rejects.toThrow(message);
  }
  const middle = { ...first, stats: { ...first.stats, timestamp: start + 500 } };
  f.trace.samples = [first, middle, last];
  await f.rebindTrace();
  expect((await verify()).status).toBe("passed");
  f.trace.launch.recordedAtUnixMs = start + 1;
  await f.rebindTrace();
  await expect(verify()).rejects.toThrow("sample outside");
}, 30_000);

test("primary trace rejects mismatched PID, time and collector errors even after rehashing", async () => {
  const f = await fullEvidenceFixture();
  const verify = () => verifyEvidence(f.root, f.candidatePath, f.reportPath);
  f.report.launch.pid++;
  await f.writeReport();
  await expect(verify()).rejects.toThrow("trace PID");
  f.report.launch.pid--;
  f.trace.start.elevated = false;
  await f.rebindTrace();
  await expect(verify()).rejects.toThrow("collector-start elevated");
  f.trace.start.elevated = true;
  for (const stamp of [Date.parse(f.report.startedAt) - 1, Date.parse(f.report.completedAt) + 1]) {
    f.trace.launch.recordedAtUnixMs = stamp;
    await f.rebindTrace();
    await expect(verify()).rejects.toThrow("outside report");
  }
  f.trace.launch.recordedAtUnixMs = Date.parse(f.report.startedAt);
  for (const key of ["result", "cleanup_error"] as const) {
    f.trace.stop[key] = "synthetic error";
    await f.rebindTrace();
    await expect(verify()).rejects.toThrow("collector-stop");
    f.trace.stop[key] = null;
  }
  await f.rebindTrace();
  expect((await verify()).status).toBe("passed");
  await f.rebindTrace("{}\n");
  await expect(verify()).rejects.toThrow("trace line 1");
}, 30_000);

test("primary trace rejects rehashed references to other paths", async () => {
  const f = await fullEvidenceFixture();
  for (const key of ["state", "trace", "resources", "image"] as const) {
    const original = f.trace.launch.paths[key];
    const other = join(f.root, "old-run", key);
    f.trace.launch.paths[key] = { requested: other, canonical: other, error: null };
    await f.rebindTrace();
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath)).rejects.toThrow(`trace paths.${key}`);
    f.trace.launch.paths[key] = original;
  }
}, 30_000);

for (const [id, name, contents] of stateCases) {
  test(`state binding: ${id} cannot submit only a log or move ${name} to another case`, () => {
    const { candidate, report } = fixture();
    const item = report.cases.find(entry => entry.id === id)!;
    const state = item.artifacts.pop()!;
    expect(state.path).toBe(`${report.launch.stateDir}/${name}`);
    expect(() => validateBinding(candidate, report, HASH)).toThrow(`case ${id} requires ${state.path}`);
    report.cases[0]!.artifacts.push(state);
    expect(() => validateBinding(candidate, report, HASH)).toThrow(`case ${id} requires ${state.path}`);
  });
  test(`state binding: ${id} rejects same-run snapshots, case aliases and old runs`, () => {
    const { candidate, report } = fixture();
    const state = report.cases.find(entry => entry.id === id)!.artifacts[1]!;
    const expected = `${report.launch.stateDir}/${name}`;
    for (const path of [`native-prototype/.runtime/${report.runId}/backup/state/${name}`, `${report.launch.stateDir}/${name.toUpperCase()}`]) {
      state.path = path;
      expect(() => validateBinding(candidate, report, HASH)).toThrow(`case ${id} requires ${expected}`);
    }
    state.path = `native-prototype/.runtime/previous-run/state/${name}`;
    expect(() => validateBinding(candidate, report, HASH)).toThrow("outside this run-id");
  });
  test(`full evidence requires the ${name} identity even when the state file exists`, async () => {
    const f = await fullEvidenceFixture();
    f.report.cases.find(entry => entry.id === id)!.artifacts.pop();
    await f.writeReport();
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath)).rejects.toThrow(`case ${id} requires ${f.report.launch.stateDir}/${name}`);
  }, 30_000);
  test(`full evidence detects equal-size edits to ${name} between verification passes`, async () => {
    const f = await fullEvidenceFixture();
    const relative = `${f.report.launch.stateDir}/${name}`;
    let changed = false;
    const readMetadata: FileSystemMetadataReader = async path => {
      if (!changed) {
        changed = true;
        // Even a final LF changed to a space preserves JSON semantics but not bytes.
        await writeFile(join(f.root, relative), contents.replace(/\n$/, " "));
      }
      return readFileSystemMetadata(path);
    };
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath, readMetadata)).rejects.toThrow(`file changed: ${relative}`);
    expect(changed).toBe(true);
  }, 30_000);
  test(`full evidence rejects a second hard link to ${name} even with the original bytes`, async () => {
    const f = await fullEvidenceFixture();
    const relative = `${f.report.launch.stateDir}/${name}`;
    await link(join(f.root, relative), join(f.root, "native-prototype/.runtime", `alias-${name}`));
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath)).rejects.toThrow(`run hard links or unknown link count: ${relative}`);
  }, 30_000);
  test(`full evidence rejects ${name} redirected to identical bytes in another state directory`, async () => {
    const f = await fullEvidenceFixture();
    const original = f.report.launch.stateDir;
    const stateDir = `native-prototype/.runtime/${f.report.runId}/alternate/state`;
    f.report.launch.stateDir = stateDir;
    await mkdir(join(f.root, stateDir), { recursive: true });
    for (const [caseId, filename, raw] of stateCases) {
      const path = `${stateDir}/${filename}`;
      f.report.cases.find(entry => entry.id === caseId)!.artifacts[1]!.path = path;
      if (filename === name) await symlink(join(f.root, original, filename), join(f.root, path), "file");
      else await f.materialize(path, raw);
    }
    await f.writeReport();
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath)).rejects.toThrow(`redirected run file: ${stateDir}/${name}`);
  }, 30_000);
}

test.if(process.platform === "win32")("full evidence accepts ASCII launch path casing for the same actual candidate", async () => {
  const f = await fullEvidenceFixture();
  f.report.launch.image = f.report.launch.image.replace(/[a-z]/g, character => character.toUpperCase());
  f.report.launch.resourceRoot = f.report.launch.resourceRoot.replace(/[a-z]/g, character => character.toUpperCase());
  await f.writeReport();
  expect((await verifyEvidence(f.root, f.candidatePath, f.reportPath)).status).toBe("passed");
}, 30_000);

for (const field of ["image", "resourceRoot"] as const) {
  test.if(process.platform === "win32")(`full evidence rejects distinct Unicode ${field} after an exact full-gate control`, async () => {
    const f = await fullEvidenceFixture();
    const alternateRoot = "native-prototype/.runtime/K";
    await f.materialize(`${alternateRoot}/app.exe`, "Different synthetic actual image and resource bytes, never executable\n");
    const expectedPath = f.report.launch[field];
    const actualPath = join(f.root, alternateRoot, ...(field === "image" ? ["app.exe"] : []));
    const expected = await realpath(expectedPath), actual = await realpath(actualPath);
    const expectedStat = await lstat(expected, { bigint: true }), actualStat = await lstat(actual, { bigint: true });
    expect(actual).not.toBe(expected);
    expect(actual.toLowerCase()).toBe(expected.toLowerCase());
    expect(`${actualStat.dev}:${actualStat.ino}`).not.toBe(`${expectedStat.dev}:${expectedStat.ino}`);
    await expect(verifyFileSystemIdentity(actual, expected, field === "image" ? "file" : "directory", "real Unicode endpoints")).rejects.toThrow("filesystem identity");
    const candidateBytes = await Bun.file(f.report.launch.image).arrayBuffer();
    const actualBytes = await Bun.file(join(f.root, alternateRoot, "app.exe")).arrayBuffer();
    expect(sha256(actualBytes)).not.toBe(sha256(candidateBytes));
    console.log(JSON.stringify({ syntheticUnicodeBoundary: field, expected, actual,
      expectedDev: String(expectedStat.dev), expectedIno: String(expectedStat.ino),
      actualDev: String(actualStat.dev), actualIno: String(actualStat.ino),
      candidateSha256: sha256(candidateBytes), actualSha256: sha256(actualBytes),
      sourceClean: true, exactFullGateControl: "passed" }));
    f.report.launch[field] = actualPath;
    await f.writeReport();
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath)).rejects.toThrow(
      field === "image" ? "recorded launched image differs from candidate app" : "resourceRoot must be the assembled candidate directory",
    );
  }, 30_000);
}

for (const field of ["image", "resourceRoot"] as const) {
  for (const signal of ["ino", "birthtimeNs"] as const) {
    test(`full evidence final rebind rejects injected ${field} ${signal} drift, not a live system claim`, async () => {
      const f = await fullEvidenceFixture(); let reads = 0;
      const target = f.report.launch[field];
      const readMetadata: FileSystemMetadataReader = async path => {
        const info = await readFileSystemMetadata(path);
        if (path === target && ++reads > 2) return { ...info, [signal]: info[signal]! + 1n };
        return info;
      };
      await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath, readMetadata)).rejects.toThrow(
        field === "image" ? "recorded launched image filesystem identity changed" : "resourceRoot filesystem identity changed",
      );
      expect(reads).toBe(4); // Both final endpoints match each other, but not the initial pair.
    }, 30_000);
  }
  test(`full evidence rejects injected ${field} unreadable/unknown metadata without fallback`, async () => {
    const f = await fullEvidenceFixture();
    const unknown: FileSystemMetadataReader = async path => path === f.report.launch[field]
      ? { ...await readFileSystemMetadata(path), ino: 0n } : readFileSystemMetadata(path);
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath, unknown)).rejects.toThrow("filesystem identity");
    const unreadable: FileSystemMetadataReader = async path => {
      if (path === f.report.launch[field]) throw new Error("synthetic metadata unavailable");
      return readFileSystemMetadata(path);
    };
    await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath, unreadable)).rejects.toThrow("synthetic metadata unavailable");
  }, 30_000);
}

test("complete synthetic structure binds without implying a real acceptance run", () => {
  const { candidate, report } = fixture();
  const result = validateBinding(candidate, report, HASH);
  expect(result.revision).toBe(candidate.source.revision);
  expect(result.runId).toBe(report.runId);
});
const inventoryPath = "tools/lib/net10-bridge-data.json";
const manifest = readFileSync(join(import.meta.dir, "../lib/net10-bridge-data.json"));
const bridgeManifest: typeof import("../lib/net10-bridge-data.json") = JSON.parse(manifest.toString("utf8"));
const noticePaths = NET10_NOTICES.map(notice => notice.path);
const net10Lock = "tools/lib/net10-bridge.lock.json";
const bridgeBuildPaths = [net10Lock, ...["BridgeCore.cs", "LhmHardware.cs", "Program.cs", "lhm-bridge.csproj"]
  .map(name => `native/app/lhm-bridge/${name}`)];
function repositoryMaterial(path: string) {
  const raw = readFileSync(join(import.meta.dir, "../..", path));
  return { path, bytes: raw.byteLength, sha256: new Bun.CryptoHasher("sha256").update(raw).digest("hex") };
}
function originalMaterial(relative: string) {
  return repositoryMaterial(`native-prototype/${relative}`);
}
function addNet10Bridge(candidate: ReturnType<typeof fixture>["candidate"]): void {
  candidate.payload = candidate.payload.filter(file => file.role !== "bridge" && !noticePaths.some(path => file.path === `candidate/${path}`));
  candidate.source.inputs = candidate.source.inputs.filter(file => !noticePaths.some(path => file.path === `native-prototype/${path}`) && !reviewPaths.includes(file.path));
  for (const path of noticePaths) {
    const original = originalMaterial(path);
    candidate.source.inputs.push(original);
    candidate.payload.push({ ...original, path: `candidate/${path}`, role: "notice" });
  }
  candidate.source.inputs.push(...reviewPaths.filter(path => !noticePaths.some(notice => `native-prototype/${notice}` === path)).map(repositoryMaterial));
  candidate.source.inputs = candidate.source.inputs.filter(file => !bridgeBuildPaths.includes(file.path));
  candidate.source.inputs.push(...bridgeBuildPaths.map(repositoryMaterial));
  for (const { relative, sha256, bytes } of bridgeManifest) {
    candidate.payload.push({ path: `candidate/${relative}`, sha256, bytes, role: relative === "lhm-bridge.exe" ? "bridge" : "resource" });
  }
  candidate.source.inputs.push({ path: inventoryPath, sha256: new Bun.CryptoHasher("sha256").update(manifest).digest("hex"), bytes: manifest.byteLength });
}
// Recreate BOTH identities after edits so the ordinary report comparison alone would pass.
function bindMatchingReport({ candidate, report }: ReturnType<typeof fixture>) {
  report.observedPayload = candidate.payload.map(({ role: _role, ...file }) => file);
  report.candidateSha256 = sha256(new TextEncoder().encode(JSON.stringify(candidate)).buffer);
  return validateBinding(candidate, report, report.candidateSha256);
}
test("complete synthetic NET10 bridge inventory binds to the same candidate", () => {
  const f = fixture();
  addNet10Bridge(f.candidate);
  expect(bindMatchingReport(f).runId).toBe(f.report.runId);
});
for (const path of reviewPaths.filter(path => !noticePaths.some(notice => `native-prototype/${notice}` === path))) {
  test(`NET10 binds exact review material even with a matching report: ${path}`, () => {
    const f = fixture();
    addNet10Bridge(f.candidate);
    const input = f.candidate.source.inputs.find(file => file.path === path)!;
    const saved = { ...input };
    const reason = `NET10 review input missing or changed: ${path}`;
    input.sha256 = HASH;
    expect(() => bindMatchingReport(f)).toThrow(reason);
    input.sha256 = saved.sha256;
    input.bytes++;
    expect(() => bindMatchingReport(f)).toThrow(reason);
    input.bytes = saved.bytes;
    input.path = path.toUpperCase();
    expect(() => bindMatchingReport(f)).toThrow(reason);
    f.candidate.source.inputs = f.candidate.source.inputs.filter(file => file !== input);
    expect(() => bindMatchingReport(f)).toThrow(reason);
  });
}
for (const path of bridgeBuildPaths) {
  test(`NET10 published bridge requires the sealed build input: ${path}`, () => {
    const f = fixture();
    addNet10Bridge(f.candidate);
    const input = f.candidate.source.inputs.find(file => file.path === path)!;
    const saved = { ...input };
    input.sha256 = HASH;
    expect(() => bindMatchingReport(f)).toThrow(`NET10 bridge build input missing or changed: ${path}`);
    input.sha256 = saved.sha256;
    input.bytes++;
    expect(() => bindMatchingReport(f)).toThrow(`NET10 bridge build input missing or changed: ${path}`);
    f.candidate.source.inputs = f.candidate.source.inputs.filter(file => file !== input);
    expect(() => bindMatchingReport(f)).toThrow(path);
  });
}
test("NET10 published bridge rejects the product AOT lock under the isolated lock name", () => {
  const f = fixture();
  addNet10Bridge(f.candidate);
  const old = repositoryMaterial("native/app/lhm-bridge/packages.lock.json");
  const input = f.candidate.source.inputs.find(file => file.path === net10Lock)!;
  Object.assign(input, { ...old, path: net10Lock });
  expect(() => bindMatchingReport(f)).toThrow(`NET10 bridge build input missing or changed: ${net10Lock}`);
});
for (const path of noticePaths) {
  test(`NET10 binds both copies of ${path} even when the report agrees`, () => {
    const f = fixture();
    addNet10Bridge(f.candidate);
    const file = f.candidate.payload.find(item => item.path === `candidate/${path}`)!;
    const source = f.candidate.source.inputs.find(item => item.path === `native-prototype/${path}`)!;
    const digest = file.sha256;
    file.sha256 = source.sha256 = HASH;
    expect(() => bindMatchingReport(f)).toThrow(`NET10 notice missing or changed in payload: ${path}`);
    file.sha256 = digest;
    expect(() => bindMatchingReport(f)).toThrow(`NET10 notice missing or changed in source inputs: ${path}`);
    source.sha256 = digest;
    file.bytes++;
    expect(() => bindMatchingReport(f)).toThrow(`NET10 notice missing or changed in payload: ${path}`);
    file.bytes--;
    f.candidate.source.inputs = f.candidate.source.inputs.filter(item => item !== source);
    expect(() => bindMatchingReport(f)).toThrow(path);
    f.candidate.source.inputs.push(source);
    f.candidate.payload = f.candidate.payload.filter(item => item !== file);
    expect(() => bindMatchingReport(f)).toThrow(path);
  });
}
test("NET10 rejects the actual 8.0.34 notice under the new name, and requires the review input", () => {
  const f = fixture();
  addNet10Bridge(f.candidate);
  const file = f.candidate.payload.find(item => item.path.endsWith("/net10-hostpack/THIRD-PARTY-NOTICES.TXT"))!;
  const old = originalMaterial("licenses/bridge-materials/runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/THIRD-PARTY-NOTICES.TXT");
  const saved = { ...file };
  file.sha256 = old.sha256;
  file.bytes = old.bytes;
  expect(() => bindMatchingReport(f)).toThrow("NET10 notice missing or changed in payload");
  Object.assign(file, saved);
  f.candidate.source.inputs = f.candidate.source.inputs.filter(item => !item.path.endsWith("/net10-hostpack/REVIEW.json"));
  expect(() => bindMatchingReport(f)).toThrow("NET10 review input missing or changed: native-prototype/licenses/net10-hostpack/REVIEW.json");
});
test("NET10 bridge rejects a jointly omitted or substituted row", () => {
  const omitted = fixture();
  addNet10Bridge(omitted.candidate);
  omitted.candidate.payload = omitted.candidate.payload.filter(file => file.path !== "candidate/HidSharp.dll");
  expect(() => bindMatchingReport(omitted)).toThrow("NET10 bridge missing: HidSharp.dll");
  const substituted = fixture();
  addNet10Bridge(substituted.candidate);
  substituted.candidate.payload.find(file => file.path === "candidate/lhm-bridge.dll")!.sha256 = "a".repeat(64);
  expect(() => bindMatchingReport(substituted)).toThrow("NET10 bridge identity mismatch: lhm-bridge.dll");
  const resized = fixture();
  addNet10Bridge(resized.candidate);
  resized.candidate.payload.find(file => file.path === "candidate/lhm-bridge.pdb")!.bytes++;
  expect(() => bindMatchingReport(resized)).toThrow("NET10 bridge identity mismatch: lhm-bridge.pdb");
});
test("NET10 bridge rejects extra sidecars and drifted source inventory", () => {
  const extra = fixture();
  addNet10Bridge(extra.candidate);
  extra.candidate.payload.push({ path: "candidate/lhm-bridge.runtimeconfig.dev.json", sha256: HASH, bytes: 1, role: "resource" });
  expect(() => bindMatchingReport(extra)).toThrow("unexpected NET10 bridge sidecar: lhm-bridge.runtimeconfig.dev.json");
  const duplicate = fixture();
  addNet10Bridge(duplicate.candidate);
  duplicate.candidate.payload.push({ ...duplicate.candidate.payload.find(file => file.role === "bridge")!, path: "candidate/assets/copy.bin", role: "resource" });
  expect(() => bindMatchingReport(duplicate)).toThrow("unexpected NET10 bridge sidecar: assets/copy.bin");
  const drifted = fixture();
  addNet10Bridge(drifted.candidate);
  drifted.candidate.source.inputs.find(file => file.path === inventoryPath)!.sha256 = HASH;
  expect(() => bindMatchingReport(drifted)).toThrow("NET10 bridge reference missing or changed in source inputs");
  drifted.candidate.source.inputs = drifted.candidate.source.inputs.filter(file => file.path !== inventoryPath);
  expect(() => bindMatchingReport(drifted)).toThrow("NET10 bridge reference missing or changed in source inputs");
});
test("NET10 bridge recognizes each dedicated output and ignores shared legacy dependencies", () => {
  const outputs = bridgeManifest.filter(file => file.relative.startsWith("lhm-bridge."));
  for (const output of outputs) {
    const f = fixture();
    const file = f.candidate.payload.find(entry => entry.path === "candidate/lhm-bridge.exe")!;
    file.sha256 = output.sha256.toLowerCase();
    file.bytes = output.bytes;
    expect(() => bindMatchingReport(f)).toThrow("NET10 bridge missing: BlackSharp.Core.dll");
  }
  const legacy = fixture();
  const shared = bridgeManifest.find(file => file.relative === "HidSharp.dll")!;
  legacy.candidate.payload.push({ path: "candidate/HidSharp.dll", sha256: shared.sha256, bytes: shared.bytes, role: "resource" });
  expect(bindMatchingReport(legacy).runId).toBe(legacy.report.runId);
});
test("review-only NET10 EXE cannot stand alone even when the report agrees", () => {
  const f = fixture();
  const bridge = f.candidate.payload.find(file => file.role === "bridge")!;
  bridge.bytes = 162304;
  bridge.sha256 = "846290F07EAEC2E73C9CB1178B5E38A94DDF5EC331F16BBF4ABBE9EF1DED5F9B";
  expect(() => bindMatchingReport(f)).toThrow("review-only NET10 bridge output: candidate/lhm-bridge.exe");
});
test("review-only NET10 outputs cannot ride alongside the sealed bridge under another name", () => {
  const f = fixture();
  addNet10Bridge(f.candidate);
  f.candidate.payload.push({ path: "candidate/assets/copy.bin", bytes: 43520, role: "notice",
    sha256: "827fbf62b5cfd02e6cb788a81d6945df3c88edd4a105b5c6d867235fbb714074" });
  expect(() => bindMatchingReport(f)).toThrow("review-only NET10 bridge output: candidate/assets/copy.bin");
});
test("superseded policy 1 cannot certify the new font payload", () => {
  const { candidate, report } = fixture();
  candidate.policyVersion = report.policyVersion = 1;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("unsupported policyVersion");
});
for (const suffix of [
  "licenses/OFL-1.1.txt",
  "licenses/FONT-ATTRIBUTION.txt",
  "licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt",
]) {
  test(`new payload cannot omit ${suffix}`, () => {
    const { candidate, report } = fixture();
    candidate.payload = candidate.payload.filter(file => file.path !== `candidate/${suffix}`);
    expect(() => validateBinding(candidate, report, HASH)).toThrow(`missing required payload file ${suffix}`);
  });
}
test("old baseline or malformed objects cannot become release evidence", () => {
  expect(() => validateBinding({}, {}, HASH)).toThrow("schemaVersion");
  expect(() => validateBinding(null, [], HASH)).toThrow("expected object");
});
for (const status of ["failed", "blocked", "skipped"]) {
  for (const id of REQUIRED_CASES) {
    test(`required ${id} with status ${status} blocks release`, () => {
      const { candidate, report } = fixture();
      report.cases.find(item => item.id === id)!.status = status;
      expect(() => validateBinding(candidate, report, HASH)).toThrow("release blocked");
    });
  }
}
test("missing, duplicate, unknown, and unrecognized-status cases are rejected", () => {
  let { candidate, report } = fixture();
  report.cases.pop();
  expect(() => validateBinding(candidate, report, HASH)).toThrow("missing required case");
  ({ candidate, report } = fixture()); report.cases.push(report.cases[0]!);
  expect(() => validateBinding(candidate, report, HASH)).toThrow("duplicate case");
  ({ candidate, report } = fixture()); report.cases[0]!.id = "historical-r11";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("unknown or duplicate");
  ({ candidate, report } = fixture()); report.cases[0]!.status = "ok";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("invalid case status");
});
test("a changed candidate, observed payload, or toolchain invalidates previous results", () => {
  let { candidate, report } = fixture();
  expect(() => validateBinding(candidate, report, "c".repeat(64))).toThrow("candidate hash mismatch");
  report.observedPayload[0]!.sha256 = "c".repeat(64);
  expect(() => validateBinding(candidate, report, HASH)).toThrow("observed payload mismatch");
  ({ candidate, report } = fixture()); report.tools.cargo = "changed";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("tool version mismatch");
});
test("dirty revision, missing locks, duplicate inputs, and missing payload roles fail", () => {
  let { candidate, report } = fixture(); candidate.source.clean = false;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("clean Git revision");
  ({ candidate, report } = fixture()); candidate.source.inputs = candidate.source.inputs.filter(file => file.path !== "bun.lock");
  expect(() => validateBinding(candidate, report, HASH)).toThrow("missing required input bun.lock");
  ({ candidate, report } = fixture()); candidate.source.inputs = candidate.source.inputs.filter(file => file.path !== "native-prototype/licenses/bridge-materials/SOURCES.json");
  expect(() => validateBinding(candidate, report, HASH)).toThrow("missing required input native-prototype/licenses/bridge-materials/SOURCES.json");
  ({ candidate, report } = fixture()); candidate.source.inputs.push(candidate.source.inputs[0]!);
  expect(() => validateBinding(candidate, report, HASH)).toThrow("duplicate path");
  ({ candidate, report } = fixture()); candidate.payload[0]!.role = "other";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("exactly one app");
});
for (const path of ["../escape", "a/../escape", "C:/outside", "//host/share/file", "a\\file", "/absolute", "a//file", "./file"]) {
  test(`unsafe evidence path is rejected: ${path}`, () => {
    const { candidate, report } = fixture(); report.cases[0]!.artifacts[0]!.path = path;
    expect(() => validateBinding(candidate, report, HASH)).toThrow("unsafe relative path");
  });
}
test("hashes, byte counts, evidence artifacts and their run-id must be real-shaped", () => {
  let { candidate, report } = fixture(); report.cases[0]!.artifacts[0]!.sha256 = "short";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("SHA-256");
  ({ candidate, report } = fixture()); report.cases[0]!.artifacts[0]!.bytes = 0;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("invalid integer");
  ({ candidate, report } = fixture()); report.cases[0]!.artifacts = [];
  expect(() => validateBinding(candidate, report, HASH)).toThrow("nonempty array");
  ({ candidate, report } = fixture()); report.cases[0]!.artifacts[0]!.path = "native-prototype/.runtime/another-run/test.log";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("outside this run-id");
});
test("runtime context cannot omit privilege, PID, isolation, games, or mixed-DPI hardware", () => {
  let { candidate, report } = fixture(); report.launch.elevated = false;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("administrator");
  ({ candidate, report } = fixture()); report.launch.pid = 0;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("invalid integer");
  ({ candidate, report } = fixture()); report.launch.stateDir = "native-prototype/state";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("isolated");
  ({ candidate, report } = fixture()); report.environment.games = [];
  expect(() => validateBinding(candidate, report, HASH)).toThrow("nonempty array");
  ({ candidate, report } = fixture()); report.environment.displays.pop();
  expect(() => validateBinding(candidate, report, HASH)).toThrow("mixed-DPI");
});
test("run and state directories must not overlap the assembled payload", () => {
  const runRoot = "native-prototype/.runtime/synthetic-run-0001";
  function rebase(base: string) {
    const { candidate, report } = fixture();
    candidate.payload = candidate.payload.map(file => ({ ...file, path: file.path.replace(/^candidate\//, `${base}/`) }));
    report.observedPayload = candidate.payload.map(({ role: _role, ...file }) => ({ ...file }));
    return { candidate, report };
  }
  for (const base of ["native-prototype/.runtime", runRoot, `${runRoot}/assembled`, `${runRoot}/fixture`, `${runRoot.toUpperCase()}/assembled`]) {
    const { candidate, report } = rebase(base);
    expect(() => validateBinding(candidate, report, HASH)).toThrow("separate from the assembled payload");
  }
  const sibling = rebase(`${runRoot}-candidate`);
  expect(validateBinding(sibling.candidate, sibling.report, HASH).runId).toBe(sibling.report.runId);
});
test("cross-list aliases of the same trace bytes must preserve exact spelling", () => {
  const { candidate, report } = fixture();
  const trace = report.cases.find(entry => entry.id === "shutdown-cleanup")!.artifacts[1]!;
  const copy = { ...trace };
  report.cases[0]!.artifacts.push(copy);
  expect(validateBinding(candidate, report, HASH).primary.trace).toEqual(trace);
  copy.path = trace.path.replace("samples.jsonl", "SAMPLES.JSONL");
  expect(() => validateBinding(candidate, report, HASH)).toThrow("conflicting file identity");
});
test("evidence before freeze, reverse chronology or no timezone is rejected", () => {
  let { candidate, report } = fixture(); report.startedAt = new Date(Date.parse(candidate.frozenAt) - 1000).toISOString();
  expect(() => validateBinding(candidate, report, HASH)).toThrow("predates");
  ({ candidate, report } = fixture()); report.completedAt = candidate.frozenAt;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("ends before start");
  ({ candidate, report } = fixture()); report.startedAt = "2026-01-01T12:00:00";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("timezone");
});
for (const field of ["appExited", "bridgeExited", "presentmonExited", "etwQuerySucceeded", "etwQueryComplete"] as const) {
  test(`cleanup ${field}=false is not success`, () => {
    const { candidate, report } = fixture(); report.cleanup[field] = false;
    expect(() => validateBinding(candidate, report, HASH)).toThrow("cleanup unconfirmed");
  });
}
test("remaining owned ETW sessions or conflicting identities block", () => {
  let { candidate, report } = fixture(); report.cleanup.remainingOwnedEtw.push("NanoStatPM-fixture");
  expect(() => validateBinding(candidate, report, HASH)).toThrow("ETW cleanup unconfirmed");
  ({ candidate, report } = fixture()); report.cases[1]!.artifacts[0]!.path = report.cases[0]!.artifacts[0]!.path;
  report.cases[1]!.artifacts[0]!.sha256 = "d".repeat(64);
  expect(() => validateBinding(candidate, report, HASH)).toThrow("conflicting file identity");
});
test("file identities detect byte mutation, size mismatch, missing file and relative root", async () => {
  const root = await mkdtemp(join(tmpdir(), "nanostat-evidence-"));
  const bytes = new TextEncoder().encode("owned synthetic fixture");
  await writeFile(join(root, "proof.txt"), bytes);
  const identity = { path: "proof.txt", bytes: bytes.byteLength, sha256: sha256(bytes.buffer) };
  await verifyIdentities(root, [identity]);
  await expect(verifyIdentities(root, [{ ...identity, bytes: identity.bytes + 1 }])).rejects.toThrow("file changed");
  await writeFile(join(root, "proof.txt"), "altered synthetic fixture");
  await expect(verifyIdentities(root, [identity])).rejects.toThrow("file changed");
  await expect(verifyIdentities(root, [{ ...identity, path: "missing.txt" }])).rejects.toThrow();
  await expect(verifyIdentities("relative-root", [identity])).rejects.toThrow();
  // Retain this uniquely-owned tiny temp fixture; no cleanup outside the test is needed.
});
test("runtime roles must resolve at collector paths and include required license files", () => {
  let { candidate, report } = fixture(); candidate.payload[1]!.path = "native/app/lhm-bridge.exe";
  expect(() => validateBinding(candidate, report, HASH)).toThrow("wrong runtime layout");
  ({ candidate, report } = fixture()); candidate.payload = candidate.payload.filter(file => !file.path.endsWith("licenses/Noto-Sans-SC-OFL.txt"));
  expect(() => validateBinding(candidate, report, HASH)).toThrow("missing required payload file");
});
for (const field of ["unknownOwnedEtw", "cleanupErrors"] as const) {
  test(`successful ETW enumeration with nonempty ${field} is not verified cleanup`, () => {
    const { candidate, report } = fixture(); report.cleanup[field].push("unresolved");
    expect(() => validateBinding(candidate, report, HASH)).toThrow(field);
  });
}
test("Git skip flags and unrecorded tracked sources cannot hide mutation", () => {
  const file = { path: "native-prototype/src/main.rs", sha256: HASH, bytes: 1 };
  validateTrackedInputs(`H ${file.path}\0`, [file]);
  expect(() => validateTrackedInputs(`h ${file.path}\0`, [file])).toThrow("unsupported Git file flags");
  expect(() => validateTrackedInputs(`S ${file.path}\0`, [file])).toThrow("unsupported Git file flags");
  expect(() => validateTrackedInputs(`H ${file.path}\0`, [])).toThrow("tracked source missing");
});
for (const name of ["WebView2Loader.dll", "lib/Microsoft.Web.WebView2.Wpf.dll", "assets/msedgewebview2.EXE",
  "EmbeddedBrowserWebView.dll", "MicrosoftEdgeWebview2Setup.exe", "MicrosoftEdgeWebView2RuntimeInstallerX64.exe",
  "node_modules/module.js", "tools/node.exe", "libnode.dll", "node.dll", "Bun.exe", "bunx.exe"]) {
  test(`rejects forbidden sidecar even in matching manifest and observation: ${name}`, () => {
    const { candidate, report } = fixture();
    const extra = { path: `candidate/${name}`, bytes: 1, sha256: HASH };
    candidate.payload.push({ ...extra, role: "notice" });
    report.observedPayload.push(extra);
    expect(() => validateBinding(candidate, report, HASH)).toThrow("runtime");
  });
}
test("assembled tree independently refuses WebView2Loader.dll with or without a manifest entry", async () => {
  const root = await mkdtemp(join(tmpdir(), "nanostat-webview-closure-"));
  await mkdir(join(root, "candidate", "tools"), { recursive: true });
  const app = { path: "candidate/app.exe", sha256: HASH, bytes: 1 };
  const loader = { ...app, path: "candidate/tools/WebView2Loader.dll" };
  for (const file of [app, loader]) await writeFile(join(root, file.path), "x");
  for (const files of [[app], [app, loader]]) {
    await expect(verifyPayloadClosure(root, app.path, files)).rejects.toThrow("WebView2 runtime");
  }
});
test("payload closure refuses missing or extra sidecars and development runtime", async () => {
  const root = await mkdtemp(join(tmpdir(), "nanostat-closure-"));
  await mkdir(join(root, "candidate")); await writeFile(join(root, "candidate", "app.exe"), "not executable");
  const files = [{ path: "candidate/app.exe", sha256: HASH, bytes: 1 }];
  await verifyPayloadClosure(root, files[0]!.path, files);
  await expect(verifyPayloadClosure(root, files[0]!.path, [...files, { path: "candidate/missing.dll", sha256: HASH, bytes: 1 }])).rejects.toThrow("file set differs");
  await writeFile(join(root, "candidate", "extra.dll"), "synthetic sidecar");
  await expect(verifyPayloadClosure(root, files[0]!.path, files)).rejects.toThrow("file set differs");
  await mkdir(join(root, "candidate", "node_modules"));
  await expect(verifyPayloadClosure(root, files[0]!.path, files)).rejects.toThrow("development runtime");
});
test("hard-linked state, artifacts and payload are not independent copies", async () => {
  const root = await mkdtemp(join(tmpdir(), "nanostat-hardlink-boundary-"));
  const runId = "synthetic-hardlink-0001", newRun = `native-prototype/.runtime/${runId}`;
  await mkdir(join(root, newRun, "state"), { recursive: true });
  await mkdir(join(root, "candidate"));
  await writeFile(join(root, "old-state.json"), "{}");
  await link(join(root, "old-state.json"), join(root, newRun, "state", "settings.json"));
  await expect(verifyRunIsolation(root, runId, `${newRun}/state`, [])).rejects.toThrow("run hard links");
  await link(join(root, "old-state.json"), join(root, newRun, "proof.txt"));
  await expect(verifyRunIsolation(root, runId, `${newRun}/state`, [{ path: `${newRun}/proof.txt`, sha256: HASH, bytes: 2 }])).rejects.toThrow("run hard links");
  await link(join(root, "old-state.json"), join(root, "candidate", "app.exe"));
  await expect(verifyPayloadClosure(root, "candidate/app.exe", [{ path: "candidate/app.exe", sha256: HASH, bytes: 2 }])).rejects.toThrow("payload hard links");
});
test("new run cannot alias an old run state directory or artifact", async () => {
  const root = await mkdtemp(join(tmpdir(), "nanostat-run-boundary-"));
  const runId = "synthetic-boundary-0001", newRun = `native-prototype/.runtime/${runId}`, oldRun = "native-prototype/.runtime/old-run-0001";
  await mkdir(join(root, newRun, "local", "state"), { recursive: true });
  await mkdir(join(root, oldRun, "state"), { recursive: true });
  await writeFile(join(root, oldRun, "state", "settings.json"), "{}");
  await writeFile(join(root, newRun, "local", "state", "settings.json"), "{}");
  await writeFile(join(root, newRun, "local", "state", "ui-preferences.json"), "{}");
  await writeFile(join(root, oldRun, "proof.txt"), "synthetic old report");
  await writeFile(join(root, newRun, "proof.txt"), "synthetic new report");
  const artifact = { path: `${newRun}/proof.txt`, sha256: HASH, bytes: 1 };
  await verifyRunIsolation(root, runId, `${newRun}/local/state`, [artifact]);
  // This Windows admin development environment supports links. No catch-and-pass fallback.
  await symlink(join(root, oldRun, "state"), join(root, newRun, "state"), process.platform === "win32" ? "junction" : "dir");
  await expect(verifyRunIsolation(root, runId, `${newRun}/state`, [artifact])).rejects.toThrow("redirected");
  await symlink(join(root, oldRun, "proof.txt"), join(root, newRun, "alias-proof.txt"), "file");
  await expect(verifyRunIsolation(root, runId, `${newRun}/local/state`, [{ ...artifact, path: `${newRun}/alias-proof.txt` }])).rejects.toThrow("redirected run file");
});
test("run isolation requires both state identities even when artifacts are empty", async () => {
  const root = await mkdtemp(join(tmpdir(), "nanostat-state-required-"));
  const runId = "synthetic-state-required-0001", stateDir = `native-prototype/.runtime/${runId}/state`;
  await mkdir(join(root, stateDir), { recursive: true });
  await writeFile(join(root, stateDir, "settings.json"), "{}");
  await expect(verifyRunIsolation(root, runId, stateDir, [])).rejects.toThrow(`ui-preferences.json`);
  await writeFile(join(root, stateDir, "ui-preferences.json"), "{}");
  await verifyRunIsolation(root, runId, stateDir, []);
});

// Policy 3: external-copy binding. All synthetic; EXEs are text files never launched.
type Policy3Stamp = { dev: string; ino: string; birthtimeNs: string };
type Policy3Snapshot = {
  status: string; release: string; startedAt: string; finishedAt: string; candidateSha256: string; files: number;
  extractionRoot: string; stateRoot: string; workingDirectory: string; stateEntries: number; workingDirectoryEntries: number;
  directories: { extraction: Policy3Stamp; state: Policy3Stamp; cwd: Policy3Stamp };
};
async function policy3EvidenceFixture() {
  const root = await realpath(await mkdtemp(join(tmpdir(), "nanostat-policy3-git-")));
  const external = await realpath(await mkdtemp(join(tmpdir(), "nanostat-policy3-copy-")));
  const copyRoot = join(external, "copy"), cwdDir = join(external, "cwd"), snapshotState = join(external, "snapshot-state");
  await mkdir(copyRoot); await mkdir(cwdDir); await mkdir(snapshotState);
  const { candidate, report } = fixture();
  candidate.policyVersion = report.policyVersion = 3;
  const typedReport = report as typeof report & {
    copyBinding?: { snapshot: { path: string; sha256: string; bytes: number } };
    launch: typeof report.launch & { copyRoot?: string };
  };
  const assembled = "native-prototype/.runtime/K";
  async function materialize(path: string, contents: string) {
    await mkdir(dirname(join(root, path)), { recursive: true });
    await writeFile(join(root, path), contents);
    const bytes = await Bun.file(join(root, path)).arrayBuffer();
    return { path, sha256: sha256(bytes), bytes: bytes.byteLength };
  }
  candidate.source.inputs = await Promise.all(candidate.source.inputs.map(file => materialize(file.path, `Synthetic source: ${file.path}\n`)));
  candidate.source.inputs.push(await materialize(".gitignore", "native-prototype/.runtime/\n"));
  fixtureGit(root, ["init", "--quiet"]);
  fixtureGit(root, ["add", "--", ...candidate.source.inputs.map(file => file.path)]);
  fixtureGit(root, ["commit", "--quiet", "-m", "Synthetic policy3 evidence fixture, not a product build"]);
  candidate.source.revision = fixtureGit(root, ["rev-parse", "HEAD"]);
  const copyContents = new Map<string, string>();
  candidate.payload = await Promise.all(candidate.payload.map(async file => {
    const relative = file.path.replace(/^candidate\//, "");
    const contents = `Synthetic candidate bytes, not executable: ${file.path}\n`;
    copyContents.set(relative, contents);
    return { ...await materialize(`${assembled}/${relative}`, contents), role: file.role };
  }));
  for (const [relative, contents] of copyContents) {
    await mkdir(dirname(join(copyRoot, relative)), { recursive: true });
    await writeFile(join(copyRoot, relative), contents);
  }
  typedReport.observedPayload = candidate.payload.map(({ role: _role, ...file }) => file);
  typedReport.launch.copyRoot = copyRoot;
  typedReport.launch.image = join(copyRoot, "app.exe");
  typedReport.launch.resourceRoot = copyRoot;
  const observation = (path: string) => ({ requested: path, canonical: path, error: null });
  const trace = {
    launch: { event: "launch-paths", schemaVersion: 1, pid: typedReport.launch.pid, recordedAtUnixMs: Date.parse(typedReport.startedAt),
      paths: { image: observation(typedReport.launch.image), resources: observation(copyRoot),
        state: observation(join(root, typedReport.launch.stateDir)), trace: observation(join(root, typedReport.launch.tracePath)), cwd: observation(cwdDir) } },
    start: { event: "collector-start", pid: typedReport.launch.pid, elevated: true, bridge_started: true, presentmon_configured: true, notices: [] },
    samples: [typedReport.startedAt, typedReport.completedAt].map((stamp, index) => ({ event: "sample", stats: {
      timestamp: Date.parse(stamp), run_time_seconds: index, cpu_usage: 15, gpu_usage: null, memory_usage: 40,
    } })),
    stop: { event: "collector-stop", result: null as string | null, cleanup_error: null as string | null },
  };
  const jsonl = () => [trace.launch, trace.start, ...trace.samples, trace.stop].map(event => JSON.stringify(event) + "\n").join("");
  const traceFile = await materialize(typedReport.launch.tracePath, jsonl());
  for (const item of typedReport.cases) {
    item.artifacts = await Promise.all(item.artifacts.map(file => {
      if (file.path === typedReport.launch.tracePath) return { ...traceFile };
      const state = stateCases.find(([, name]) => file.path === `${typedReport.launch.stateDir}/${name}`);
      return materialize(file.path, state?.[2] ?? `Synthetic case artifact: ${item.id}\n`);
    }));
  }
  const candidatePath = "native-prototype/.runtime/candidate.json";
  const reportPath = `native-prototype/.runtime/${typedReport.runId}/report.json`;
  const candidateFile = await materialize(candidatePath, JSON.stringify(candidate));
  typedReport.candidateSha256 = candidateFile.sha256;
  const stamp = async (path: string) => {
    const info = await lstat(path, { bigint: true });
    return { dev: String(info.dev), ino: String(info.ino), birthtimeNs: String(info.birthtimeNs) };
  };
  const saved: Policy3Snapshot = {
    status: "prelaunch-snapshot", release: "blocked",
    startedAt: new Date(Date.parse(typedReport.startedAt) - 400).toISOString(),
    finishedAt: new Date(Date.parse(typedReport.startedAt) - 300).toISOString(),
    candidateSha256: typedReport.candidateSha256, files: candidate.payload.length,
    extractionRoot: copyRoot, stateRoot: snapshotState, workingDirectory: cwdDir,
    stateEntries: 0, workingDirectoryEntries: 0,
    directories: { extraction: await stamp(copyRoot), state: await stamp(snapshotState), cwd: await stamp(cwdDir) },
  };
  const snapshotPath = `native-prototype/.runtime/${typedReport.runId}/prelaunch.json`;
  async function rewriteSnapshot(next: Policy3Snapshot = saved, raw?: string) {
    typedReport.copyBinding = { snapshot: await materialize(snapshotPath, raw ?? JSON.stringify(next)) };
  }
  async function writeReport() {
    await materialize(reportPath, JSON.stringify(typedReport));
    expect(fixtureGit(root, ["status", "--porcelain=v1", "--untracked-files=all"])).toBe("");
  }
  await rewriteSnapshot();
  await writeReport();
  expect((await verifyEvidence(root, candidatePath, reportPath)).status).toBe("passed");
  async function rebindTrace(contents = jsonl()) {
    const updated = await materialize(typedReport.launch.tracePath, contents);
    for (const item of typedReport.cases) {
      for (const file of item.artifacts) if (file.path === updated.path) Object.assign(file, updated);
    }
    await writeReport();
  }
  async function replaceCopy() {
    const moved = join(external, "copy-old");
    await rename(copyRoot, moved);
    await mkdir(copyRoot);
    for (const [relative, contents] of copyContents) {
      await mkdir(dirname(join(copyRoot, relative)), { recursive: true });
      await writeFile(join(copyRoot, relative), contents);
    }
  }
  return { root, external, copyRoot, cwdDir, snapshotState, candidate, report: typedReport, candidatePath, reportPath,
    snapshot: saved, snapshotPath, writeReport, rewriteSnapshot, materialize, trace, jsonl, rebindTrace, replaceCopy };
}
type Policy3Fixture = Awaited<ReturnType<typeof policy3EvidenceFixture>>;
async function expectPolicy3Blocked(f: Policy3Fixture, message: string | RegExp) {
  await expect(verifyEvidence(f.root, f.candidatePath, f.reportPath)).rejects.toThrow(message);
}

test("policy 3 accepts an exact synthetic external copy binding without running an EXE", async () => {
  const f = await policy3EvidenceFixture();
  expect((await verifyEvidence(f.root, f.candidatePath, f.reportPath)).runId).toBe(f.report.runId);
}, 30_000);
test("policy 3 rejects cross-version pairing and superseded policy versions", async () => {
  const mixed = await policy3EvidenceFixture();
  mixed.report.policyVersion = 2; await mixed.writeReport();
  await expectPolicy3Blocked(mixed, "policyVersion differ");
  const old = await policy3EvidenceFixture();
  old.candidate.policyVersion = old.report.policyVersion = 4;
  old.report.candidateSha256 = (await old.materialize(old.candidatePath, JSON.stringify(old.candidate))).sha256;
  await old.writeReport();
  await expectPolicy3Blocked(old, "unsupported policyVersion");
}, 30_000);
test("policy 3 requires launch.copyRoot, external layout and copyBinding field sets", async () => {
  const missing = await policy3EvidenceFixture();
  delete missing.report.launch.copyRoot; await missing.writeReport();
  await expectPolicy3Blocked(missing, "launch: unknown or missing fields");
  const extra = await policy3EvidenceFixture();
  (extra.report.launch as unknown as Record<string, unknown>).extra = "field"; await extra.writeReport();
  await expectPolicy3Blocked(extra, "launch: unknown or missing fields");
  const noBinding = await policy3EvidenceFixture();
  delete (noBinding.report as unknown as Record<string, unknown>).copyBinding; await noBinding.writeReport();
  await expectPolicy3Blocked(noBinding, "copyBinding: expected object");
  const badRoot = await policy3EvidenceFixture();
  badRoot.report.launch.resourceRoot = join(badRoot.root, "native-prototype/.runtime/K"); await badRoot.writeReport();
  await expectPolicy3Blocked(badRoot, "resourceRoot must equal launch.copyRoot");
  const badImage = await policy3EvidenceFixture();
  badImage.report.launch.copyRoot = badImage.copyRoot;
  badImage.report.launch.image = join(badImage.copyRoot, "renamed.exe"); await badImage.writeReport();
  await expectPolicy3Blocked(badImage, "candidate app name under launch.copyRoot");
}, 30_000);
test("policy 3 rejects a copyRoot that is not independent or canonical", async () => {
  const inside = await policy3EvidenceFixture();
  inside.report.launch.copyRoot = join(inside.root, "native-prototype"); await inside.writeReport();
  await expectPolicy3Blocked(inside, "launch.copyRoot");
  const equal = await policy3EvidenceFixture();
  equal.report.launch.copyRoot = equal.root; await equal.writeReport();
  await expectPolicy3Blocked(equal, "launch.copyRoot");
  const relative = await policy3EvidenceFixture();
  relative.report.launch.copyRoot = "relative\\copy"; await relative.writeReport();
  await expectPolicy3Blocked(relative, "launch.copyRoot");
}, 30_000);
test("policy 3 rejects a redirector at copyRoot", async () => {
  const f = await policy3EvidenceFixture();
  const junction = join(f.external, "copy-junction");
  await symlink(f.copyRoot, junction, process.platform === "win32" ? "junction" : "dir");
  f.report.launch.copyRoot = junction; f.report.launch.resourceRoot = junction;
  f.report.launch.image = join(junction, "app.exe");
  f.snapshot.extractionRoot = junction; f.snapshot.directories.extraction = await (async () => {
    const info = await lstat(f.copyRoot, { bigint: true });
    return { dev: String(info.dev), ino: String(info.ino), birthtimeNs: String(info.birthtimeNs) };
  })();
  await f.rewriteSnapshot(); await f.writeReport();
  await expectPolicy3Blocked(f, "launch.copyRoot");
}, 30_000);
test("policy 3 rejects external copy content drift and layout sidecars", async () => {
  const tampered = await policy3EvidenceFixture();
  await writeFile(join(tampered.copyRoot, "app.exe"), "tampered bytes");
  await expectPolicy3Blocked(tampered, "file bytes");
  const extra = await policy3EvidenceFixture();
  await writeFile(join(extra.copyRoot, "extra.txt"), "sidecar");
  await expectPolicy3Blocked(extra, "extra extraction file: extra.txt");
  const missing = await policy3EvidenceFixture();
  await rm(join(missing.copyRoot, "app.exe"));
  await expectPolicy3Blocked(missing, "missing extraction file");
  const emptyDir = await policy3EvidenceFixture();
  await mkdir(join(emptyDir.copyRoot, "empty"));
  await expectPolicy3Blocked(emptyDir, "unlisted extraction directory");
  const runtime = await policy3EvidenceFixture();
  await writeFile(join(runtime.copyRoot, "bun.exe"), "synthetic runtime name");
  await expectPolicy3Blocked(runtime, "development runtime in payload");
  const hard = await policy3EvidenceFixture();
  await link(join(hard.copyRoot, "app.exe"), join(hard.external, "app-hardlink.exe"));
  await expectPolicy3Blocked(hard, "hard links");
}, 60_000);
test("policy 3 rejects snapshot pin, format, time and directory identity mismatches", async () => {
  const digest = await policy3EvidenceFixture();
  digest.snapshot.candidateSha256 = "0".repeat(64); await digest.rewriteSnapshot(); await digest.writeReport();
  await expectPolicy3Blocked(digest, "snapshot candidate SHA-256 mismatch");
  const count = await policy3EvidenceFixture();
  count.snapshot.files++; await count.rewriteSnapshot(); await count.writeReport();
  await expectPolicy3Blocked(count, "snapshot file count mismatch");
  const pretty = await policy3EvidenceFixture();
  await pretty.rewriteSnapshot(pretty.snapshot, JSON.stringify(pretty.snapshot, null, 2)); await pretty.writeReport();
  await expectPolicy3Blocked(pretty, "expected a single compact snapshot");
  const early = await policy3EvidenceFixture();
  early.snapshot.startedAt = new Date(Date.parse(early.candidate.frozenAt) - 2000).toISOString();
  early.snapshot.finishedAt = new Date(Date.parse(early.candidate.frozenAt) - 1000).toISOString();
  await early.rewriteSnapshot(); await early.writeReport();
  await expectPolicy3Blocked(early, "snapshot predates frozen candidate");
  const late = await policy3EvidenceFixture();
  late.snapshot.finishedAt = new Date(Date.parse(late.report.startedAt) + 10).toISOString();
  await late.rewriteSnapshot(); await late.writeReport();
  await expectPolicy3Blocked(late, "snapshot time inconsistent with launch");
  const path = await policy3EvidenceFixture();
  path.snapshot.extractionRoot = join(path.external, "other"); await path.rewriteSnapshot(); await path.writeReport();
  await expectPolicy3Blocked(path, "snapshot extraction path mismatch");
  const cwd = await policy3EvidenceFixture();
  cwd.snapshot.workingDirectory = join(cwd.external, "other-cwd"); await cwd.rewriteSnapshot(); await cwd.writeReport();
  await expectPolicy3Blocked(cwd, "snapshot cwd path mismatch");
  const bumpUniqueIno = (f: Policy3Fixture, key: "extraction" | "cwd") => {
    const dirs = f.snapshot.directories;
    const taken = new Set(Object.entries(dirs).filter(([k]) => k !== key).map(([, v]) => v.ino));
    let next = BigInt(dirs[key].ino) + 1n;
    while (taken.has(String(next))) next++;
    dirs[key].ino = String(next);
  };
  const extId = await policy3EvidenceFixture();
  bumpUniqueIno(extId, "extraction");
  await extId.rewriteSnapshot(); await extId.writeReport();
  await expectPolicy3Blocked(extId, "snapshot extraction directory identity mismatch");
  const cwdId = await policy3EvidenceFixture();
  bumpUniqueIno(cwdId, "cwd");
  await cwdId.rewriteSnapshot(); await cwdId.writeReport();
  await expectPolicy3Blocked(cwdId, "snapshot cwd directory identity mismatch");
}, 60_000);
test("policy 3 rejects a same-path copyRoot replacement observed after launch", async () => {
  const f = await policy3EvidenceFixture();
  await f.replaceCopy();
  await expectPolicy3Blocked(f, "snapshot extraction directory identity mismatch");
}, 30_000);
test("policy 3 rejects trace path redirection to the repository or a non-independent cwd", async () => {
  const repoImage = await policy3EvidenceFixture();
  const repoApp = join(repoImage.root, "native-prototype/.runtime/K/app.exe");
  const tampered = JSON.parse(JSON.stringify(repoImage.trace));
  tampered.launch.paths.image = { requested: repoApp, canonical: repoApp, error: null };
  tampered.launch.paths.resources = { requested: join(repoImage.root, "native-prototype/.runtime/K"), canonical: join(repoImage.root, "native-prototype/.runtime/K"), error: null };
  await repoImage.rebindTrace([tampered.launch, tampered.start, ...tampered.samples, tampered.stop].map(e => JSON.stringify(e) + "\n").join(""));
  await expectPolicy3Blocked(repoImage, "primary trace paths.image");
  const repoCwd = await policy3EvidenceFixture();
  const inner = JSON.parse(JSON.stringify(repoCwd.trace));
  inner.launch.paths.cwd = { requested: repoCwd.root, canonical: repoCwd.root, error: null };
  await repoCwd.rebindTrace([inner.launch, inner.start, ...inner.samples, inner.stop].map(e => JSON.stringify(e) + "\n").join(""));
  await expectPolicy3Blocked(repoCwd, "trace paths.cwd");
}, 60_000);
