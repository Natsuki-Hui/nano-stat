import { expect, test } from "bun:test";
import { mkdtemp, writeFile, mkdir, symlink, link } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { REQUIRED_CASES, REQUIRED_PAYLOAD_FILES, sha256, validateBinding, verifyIdentities, verifyPayloadClosure, verifyRunIsolation, validateTrackedInputs } from "../evidence.ts";

// Synthetic structures only: these are NOT reports of UI, games, sensors, or licenses.
const HASH = "a".repeat(64);
function fixture() {
  const root = resolve("synthetic-candidate");
  const runId = "synthetic-run-0001";
  const identity = (path: string) => ({ path, sha256: HASH, bytes: 1 });
  const inputs = [
    "native-prototype/Cargo.toml", "native-prototype/Cargo.lock", "native-prototype/build.rs",
    "native-prototype/build-support.rs", "native-prototype/windows_resources.rs",
    "native-prototype/resource_root_check.rs", "native/app/lhm-bridge/Program.cs",
    "native/app/lhm-bridge/lhm-bridge.csproj", "native/app/lhm-bridge/packages.lock.json",
    "package.json", "bun.lock", "tools/evidence.ts", "tools/verify-assets.ts", "tools/lib/paths.ts",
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
    launch: { pid: 123, elevated: true, image: resolve(root, "candidate/app.exe"), resourceRoot: resolve(root, "candidate"), stateDir: `native-prototype/.runtime/${runId}/fixture/state` },
    environment: { os: "synthetic Windows", osBuild: "fixture", sessionId: 1, gpus: ["fixture"], games: ["fixture"], displays: [
      { id: "A", width: 1920, height: 1080, dpiX: 96, dpiY: 96 },
      { id: "B", width: 3840, height: 2160, dpiX: 144, dpiY: 144 },
    ] },
    cases: REQUIRED_CASES.map(id => ({ id: String(id), status: String("passed"), notes: "Synthetic validator test, never a real acceptance result", artifacts: [identity(`native-prototype/.runtime/${runId}/${id}.txt`)] })),
    cleanup: { appExited: true, bridgeExited: true, presentmonExited: true, etwQuerySucceeded: true, etwQueryComplete: true, remainingOwnedEtw: [] as string[], unknownOwnedEtw: [] as string[], cleanupErrors: [] as string[] },
  };
  return { candidate, report };
}

test("complete synthetic structure binds without implying a real acceptance run", () => {
  const { candidate, report } = fixture();
  const result = validateBinding(candidate, report, HASH);
  expect(result.revision).toBe(candidate.source.revision);
  expect(result.runId).toBe(report.runId);
});
test("superseded policy 1 cannot certify the new font payload", () => {
  const { candidate, report } = fixture();
  candidate.policyVersion = report.policyVersion = 1;
  expect(() => validateBinding(candidate, report, HASH)).toThrow("unsupported policyVersion");
});
for (const suffix of ["licenses/OFL-1.1.txt", "licenses/FONT-ATTRIBUTION.txt"]) {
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
