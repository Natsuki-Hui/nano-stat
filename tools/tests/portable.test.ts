import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { link, lstat, mkdir, mkdtemp, readdir, realpath, rename, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { REQUIRED_PAYLOAD_FILES, sha256, type FileIdentity } from "../evidence.ts";
import { verifyPortable } from "../verify-portable.ts";

// Every fixture is uniquely owned under system tmp. No real EXE, ZIP, product,
// report, evidence run, shell, or repository mutation is involved. Retain fixtures.
const ASSEMBLED = "frozen/assembled";
const CANDIDATE = "metadata/candidate.json";
type Payload = FileIdentity & { role: string };
type Candidate = {
  schemaVersion: number; policyVersion: number;
  source: { revision: string; clean: boolean; inputs: FileIdentity[] };
  payload: Payload[]; tools: Record<string, string>; frozenAt: string;
};
type Fixture = { base: string; repository: string; extracted: string; outside: string; cwd: string; candidate: Candidate };
function identity(relative: string, content: string): FileIdentity {
  const raw = new TextEncoder().encode(content);
  return { path: relative, bytes: raw.byteLength, sha256: sha256(raw.buffer) };
}
async function writeCandidate(f: Fixture, value: unknown = f.candidate): Promise<void> {
  await writeFile(path.join(f.repository, CANDIDATE), JSON.stringify(value));
}
async function fixture(): Promise<Fixture> {
  const base = await realpath(await mkdtemp(path.join(tmpdir(), "nanostat-portable-owned-")));
  const repository = path.join(base, "repo"), extracted = path.join(base, "extract");
  const outside = path.join(base, "outside"), cwd = path.join(base, "different-cwd");
  for (const directory of [repository, extracted, outside, cwd, path.join(repository, "metadata")]) await mkdir(directory);
  const runtime = [
    ["app.exe", "app"], ["lhm-bridge.exe", "bridge"], ["tools/PresentMon-2.6.0-x64.exe", "presentmon"],
    ...REQUIRED_PAYLOAD_FILES.map(file => [file, "notice"]),
    ["assets/theme.txt", "resource"],
  ];
  const payload: Payload[] = [];
  for (const [suffix, role] of runtime) {
    const content = `synthetic placeholder only: ${suffix}`;
    payload.push({ ...identity(`${ASSEMBLED}/${suffix}`, content), role: role! });
    for (const root of [extracted, path.join(repository, ASSEMBLED)]) {
      const file = path.join(root, suffix!);
      await mkdir(path.dirname(file), { recursive: true });
      await writeFile(file, content);
    }
  }
  // Full synthetic candidate shape; uninspected metadata is NOT authenticated.
  const inputs = [
    "native-prototype/Cargo.toml", "native-prototype/Cargo.lock", "native-prototype/build.rs",
    "native-prototype/build-support.rs", "native-prototype/windows_resources.rs",
    "native-prototype/resource_root_check.rs", "native/app/lhm-bridge/Program.cs",
    "native/app/lhm-bridge/lhm-bridge.csproj", "native/app/lhm-bridge/packages.lock.json",
    "package.json", "bun.lock", "tools/evidence.ts", "tools/verify-assets.ts", "tools/lib/paths.ts",
  ].map(file => identity(file, "synthetic source identity only"));
  const candidate = { schemaVersion: 1, policyVersion: 2, source: { revision: "b".repeat(40), clean: true, inputs }, payload,
    tools: { rustc: "synthetic", cargo: "synthetic", bun: Bun.version, dotnet: "synthetic", powershell: "synthetic", windowsSdk: "synthetic" },
    frozenAt: "2026-01-01T00:00:00Z" };
  const f = { base, repository, extracted, outside, cwd, candidate };
  await writeCandidate(f);
  return f;
}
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
  await visit(root, "");
  return JSON.stringify(rows);
}
async function rejectedWithoutWrite(f: Fixture, message?: string): Promise<void> {
  const before = await snapshot(f.base);
  if (message) await expect(verifyPortable(f.repository, CANDIDATE, f.extracted)).rejects.toThrow(message);
  else await expect(verifyPortable(f.repository, CANDIDATE, f.extracted)).rejects.toThrow();
  expect(await snapshot(f.base)).toBe(before);
}
function addPayload(f: Fixture, suffix: string, role = "resource"): void {
  f.candidate.payload.push({ ...identity(`${ASSEMBLED}/${suffix}`, "synthetic sidecar"), role });
}
async function addFile(f: Fixture, suffix: string, content = "synthetic sidecar"): Promise<void> {
  const file = path.join(f.extracted, suffix);
  await mkdir(path.dirname(file), { recursive: true });
  await writeFile(file, content);
}

test("complete synthetic independent extraction verifies content only, always release blocked, without writes", async () => {
  const f = await fixture(), before = await snapshot(f.base);
  const result = await verifyPortable(f.repository, CANDIDATE, f.extracted);
  expect(result).toEqual({ status: "content-verified", release: "blocked", extractionRoot: await realpath(f.extracted), files: f.candidate.payload.length,
    candidateSha256: sha256(await Bun.file(path.join(f.repository, CANDIDATE)).arrayBuffer()) });
  expect(await snapshot(f.base)).toBe(before);
  // Source/build claims and a different repository assembled payload are not checked.
  await writeFile(path.join(f.repository, ASSEMBLED, "app.exe"), "changed repo placeholder (not launched)");
  f.candidate.tools.bun = "not the running Bun version";
  f.candidate.source.inputs[0]!.sha256 = "f".repeat(64);
  await writeCandidate(f);
  expect((await verifyPortable(f.repository, CANDIDATE, f.extracted)).release).toBe("blocked");
});
test("optional expected candidate SHA-256 pins the exact manifest without writing", async () => {
  const f = await fixture(), before = await snapshot(f.base);
  const expected = sha256(await Bun.file(path.join(f.repository, CANDIDATE)).arrayBuffer());
  expect((await verifyPortable(f.repository, CANDIDATE, f.extracted, expected.toUpperCase())).candidateSha256).toBe(expected);
  expect(await snapshot(f.base)).toBe(before);
  const different = `${expected[0] === "0" ? "1" : "0"}${expected.slice(1)}`;
  await expect(verifyPortable(f.repository, CANDIDATE, f.extracted, different))
    .rejects.toThrow("candidate SHA-256 does not match expectedCandidateSha256");
  expect(await snapshot(f.base)).toBe(before);
});
test("optional expected candidate SHA-256 rejects malformed values without writing", async () => {
  const f = await fixture();
  const before = await snapshot(f.base);
  await expect(verifyPortable(f.repository, CANDIDATE, f.extracted, "not-a-sha256"))
    .rejects.toThrow("expectedCandidateSha256 must be a 64-hex SHA-256");
  expect(await snapshot(f.base)).toBe(before);
});
test("portable preflight rejects an EXE-only NET10 candidate before reading extracted bytes", async () => {
  const f = await fixture();
  const bridgeManifest: typeof import("../lib/net10-bridge-data.json") = JSON.parse(readFileSync(path.join(import.meta.dir, "../lib/net10-bridge-data.json"), "utf8"));
  const bridge = bridgeManifest.find(file => file.relative === "lhm-bridge.exe")!;
  const entry = f.candidate.payload.find(file => file.role === "bridge")!;
  entry.sha256 = bridge.sha256;
  entry.bytes = bridge.bytes;
  await writeCandidate(f);
  await rejectedWithoutWrite(f, "NET10 bridge missing: BlackSharp.Core.dll");
});
test("portable preflight rejects a renamed review-only NET10 PDB before reading extracted bytes", async () => {
  const f = await fixture();
  f.candidate.payload.push({ path: `${ASSEMBLED}/assets/extra.bin`, role: "resource", bytes: 36716,
    sha256: "4890DB1729197CFD4F85433263E34518423A223564E03580DE8374ED51EE2064" });
  await writeCandidate(f);
  await rejectedWithoutWrite(f, `review-only NET10 bridge output: ${ASSEMBLED}/assets/extra.bin`);
});
test("portable preflight rejects missing NET10 hostpack material even with all 203 bridge files listed", async () => {
  const f = await fixture();
  const rows: typeof import("../lib/net10-bridge-data.json") = JSON.parse(readFileSync(path.join(import.meta.dir, "../lib/net10-bridge-data.json"), "utf8"));
  f.candidate.payload = f.candidate.payload.filter(item => item.role !== "bridge");
  for (const { relative, bytes, sha256 } of rows) {
    f.candidate.payload.push({ path: `${ASSEMBLED}/${relative}`, bytes, sha256, role: relative === "lhm-bridge.exe" ? "bridge" : "resource" });
  }
  const hid = f.candidate.payload.find(item => item.path.endsWith("/hidsharp/2.6.4/LICENSE.txt"))!;
  const raw = await Bun.file(path.join(import.meta.dir, "../../native-prototype/licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt")).arrayBuffer();
  hid.bytes = raw.byteLength;
  hid.sha256 = sha256(raw);
  await writeCandidate(f);
  await rejectedWithoutWrite(f, "NET10 notice missing or changed in payload: licenses/net10-hostpack/LICENSE.TXT");
});
test("payload SHA-256 accepts 64 hexadecimal characters in either case", async () => {
  const f = await fixture();
  for (const file of f.candidate.payload) file.sha256 = file.sha256.toUpperCase();
  await writeCandidate(f);
  expect((await verifyPortable(f.repository, CANDIDATE, f.extracted)).status).toBe("content-verified");
});

for (const unsafe of [
  "../escape.exe", "/absolute.exe", "C:/absolute.exe", "C:relative.exe", "//host/share/file.exe", "\\\\host\\share\\file.exe",
  `${ASSEMBLED}/a\\file.exe`, `${ASSEMBLED}/a//file.exe`, `${ASSEMBLED}/./file.exe`, `${ASSEMBLED}/../file.exe`,
  `${ASSEMBLED}/stream:ads`, `${ASSEMBLED}/control\u0000.exe`, `${ASSEMBLED}/control\u001f.exe`, `${ASSEMBLED}/control\u007f.exe`, `${ASSEMBLED}/control\u0085.exe`,
  `${ASSEMBLED}/con.txt`, `${ASSEMBLED}/CON .txt`, `${ASSEMBLED}/NUL`, `${ASSEMBLED}/LPT1.log`, `${ASSEMBLED}/COM¹.txt`, `${ASSEMBLED}/CONOUT$.txt`,
  `${ASSEMBLED}/trailing./x`, `${ASSEMBLED}/trailing /x`, `${ASSEMBLED}/bad?.exe`, "",
]) {
  test(`rejects noncanonical payload path ${JSON.stringify(unsafe)}`, async () => {
    const f = await fixture(); f.candidate.payload[0]!.path = unsafe; await writeCandidate(f);
    await rejectedWithoutWrite(f, unsafe === "" ? "nonempty path" : "canonical forward-relative path");
  });
}
for (const unsafe of ["../candidate.json", "/candidate.json", "C:/candidate.json", "metadata\\candidate.json", "metadata//candidate.json", "metadata/candidate.json:ads"]) {
  test(`rejects unsafe candidate path before reading ${JSON.stringify(unsafe)}`, async () => {
    const f = await fixture(), before = await snapshot(f.base);
    await expect(verifyPortable(f.repository, unsafe, f.extracted)).rejects.toThrow("canonical forward-relative path");
    expect(await snapshot(f.base)).toBe(before);
  });
}
for (const [label, value] of [["null", null], ["array", []], ["empty object", {}], ["scalar", "candidate"]] as const) {
  test(`rejects malformed candidate object ${label}`, async () => {
    const f = await fixture(); await writeCandidate(f, value); await rejectedWithoutWrite(f);
  });
}
for (const [label, change, message] of [
  ["old policy", (f: Fixture) => { f.candidate.policyVersion = 1; }, "policyVersion"],
  ["old schema", (f: Fixture) => { f.candidate.schemaVersion = 2; }, "schemaVersion"],
  ["uppercase revision", (f: Fixture) => { f.candidate.source.revision = "B".repeat(40); }, "revision"],
  ["short revision", (f: Fixture) => { f.candidate.source.revision = "b".repeat(39); }, "revision"],
  ["nonhex revision", (f: Fixture) => { f.candidate.source.revision = "z".repeat(40); }, "revision"],
  ["dirty source", (f: Fixture) => { f.candidate.source.clean = false; }, "clean true"],
  ["empty payload", (f: Fixture) => { f.candidate.payload = []; }, "nonempty array"],
  ["wrong byte count", (f: Fixture) => { f.candidate.payload[0]!.bytes += 1; }, "bytes mismatch"],
  ["zero bytes", (f: Fixture) => { f.candidate.payload[0]!.bytes = 0; }, "positive safe integer"],
  ["negative bytes", (f: Fixture) => { f.candidate.payload[0]!.bytes = -1; }, "positive safe integer"],
  ["fractional bytes", (f: Fixture) => { f.candidate.payload[0]!.bytes = 1.5; }, "positive safe integer"],
  ["unsafe integer bytes", (f: Fixture) => { f.candidate.payload[0]!.bytes = Number.MAX_SAFE_INTEGER + 1; }, "positive safe integer"],
  ["short hash", (f: Fixture) => { f.candidate.payload[0]!.sha256 = "a".repeat(63); }, "64-hex"],
  ["nonhex hash", (f: Fixture) => { f.candidate.payload[0]!.sha256 = "z".repeat(64); }, "64-hex"],
  ["wrong hash", (f: Fixture) => { f.candidate.payload[0]!.sha256 = "a".repeat(64); }, "hash mismatch"],
  ["empty role", (f: Fixture) => { f.candidate.payload[0]!.role = ""; }, "role"],
  ["whitespace role", (f: Fixture) => { f.candidate.payload[0]!.role = " notice "; }, "role"],
  ["control role", (f: Fixture) => { f.candidate.payload[0]!.role = "notice\n"; }, "role"],
  ["C1 control role", (f: Fixture) => { f.candidate.payload[0]!.role = "notice\u0085"; }, "role"],
  ["missing app role", (f: Fixture) => { f.candidate.payload[0]!.role = "other"; }, "exactly one app"],
  ["duplicate app role", (f: Fixture) => { f.candidate.payload[3]!.role = "app"; }, "exactly one app"],
  ["wrong bridge role", (f: Fixture) => { f.candidate.payload[1]!.role = "other"; }, "exactly one bridge"],
  ["wrong PM role", (f: Fixture) => { f.candidate.payload[2]!.role = "other"; }, "exactly one presentmon"],
  ["wrong bridge layout", (f: Fixture) => { f.candidate.payload[1]!.path = `${ASSEMBLED}/bridge.exe`; }, "runtime layout"],
  ["wrong PM layout", (f: Fixture) => { f.candidate.payload[2]!.path = `${ASSEMBLED}/PresentMon.exe`; }, "runtime layout"],
  ["app not exe", (f: Fixture) => { f.candidate.payload[0]!.path = `${ASSEMBLED}/app.txt`; }, "app must be an EXE"],
  ["app at repository root", (f: Fixture) => { f.candidate.payload[0]!.path = "app.exe"; }, "dedicated assembled"],
  ["outside assembled", (f: Fixture) => { f.candidate.payload[f.candidate.payload.length - 1]!.path = "outside/theme.txt"; }, "outside assembled"],
  ["duplicate identity", (f: Fixture) => { f.candidate.payload.push({ ...f.candidate.payload[0]! }); }, "duplicate"],
  ["conflicting duplicate identity", (f: Fixture) => { f.candidate.payload.push({ ...f.candidate.payload[0]!, sha256: "a".repeat(64) }); }, "duplicate"],
  ["casefold file duplicate", (f: Fixture) => { f.candidate.payload.push({ ...f.candidate.payload[0]!, path: `${ASSEMBLED}/APP.exe` }); }, "case conflict"],
  ["casefold directory conflict", (f: Fixture) => { addPayload(f, "Assets/other.txt"); }, "case conflict"],
  ["file-directory conflict", (f: Fixture) => { addPayload(f, "app.exe/child.txt"); }, "file/directory conflict"],
] as const) {
  test(`rejects candidate ${label}`, async () => {
    const f = await fixture(); change(f); await writeCandidate(f); await rejectedWithoutWrite(f, message);
  });
}
for (const field of ["path", "sha256", "bytes", "role"] as const) {
  test(`rejects missing payload field ${field}`, async () => {
    const f = await fixture(); delete (f.candidate.payload[0] as Partial<Payload>)[field]; await writeCandidate(f);
    await rejectedWithoutWrite(f);
  });
}
for (const [field, invalid] of [["path", 3], ["sha256", 3], ["bytes", "1"], ["role", 3]] as const) {
  test(`rejects wrong payload field type ${field}`, async () => {
    const f = await fixture();
    const value = JSON.parse(JSON.stringify(f.candidate)) as { payload: Record<string, unknown>[] };
    value.payload[0]![field] = invalid; await writeCandidate(f, value); await rejectedWithoutWrite(f);
  });
}
for (const suffix of REQUIRED_PAYLOAD_FILES) {
  test(`rejects omitted mandatory notice/license ${suffix}`, async () => {
    const f = await fixture(); f.candidate.payload = f.candidate.payload.filter(file => file.path !== `${ASSEMBLED}/${suffix}`);
    await writeCandidate(f); await rejectedWithoutWrite(f, "missing required payload file");
  });
}
for (const name of ["node_modules/module.js", "bun.exe", "NODE.exe", "tools/bunx.exe", "assets/libNode.dll", "node.dll"]) {
  test(`rejects development runtime even when listed: ${name}`, async () => {
    const f = await fixture(); addPayload(f, name); await addFile(f, name); await writeCandidate(f);
    await rejectedWithoutWrite(f, "development runtime");
  });
  test(`rejects unlisted development runtime: ${name}`, async () => {
    const f = await fixture(); await addFile(f, name); await rejectedWithoutWrite(f, "development runtime");
  });
}
for (const name of ["WebView2Loader.dll", "tools/MsEdgeWebView2.exe", "assets/Microsoft.Web.WebView2.Core.DLL",
  "Microsoft.Web.WebView2.WinForms.dll", "EmbeddedBrowserWebView.dll", "MicrosoftEdgeWebView2RuntimeInstallerX64.exe"]) {
  test(`rejects WebView2 runtime even when listed: ${name}`, async () => {
    const f = await fixture(); addPayload(f, name, "notice"); await addFile(f, name); await writeCandidate(f);
    await rejectedWithoutWrite(f, "WebView2 runtime");
  });
  test(`rejects unlisted WebView2 runtime: ${name}`, async () => {
    const f = await fixture(); await addFile(f, name); await rejectedWithoutWrite(f, "WebView2 runtime");
  });
}
test("names in documentation are not runtime binaries", async () => {
  const f = await fixture();
  for (const name of ["licenses/WebView2Loader.dll.txt", "licenses/Microsoft.Web.WebView2.Core.md", "licenses/Node.exe-LICENSE.txt"]) {
    addPayload(f, name, "notice"); await addFile(f, name);
  }
  await writeCandidate(f);
  expect((await verifyPortable(f.repository, CANDIDATE, f.extracted)).status).toBe("content-verified");
});
test("rejects extra file", async () => { const f = await fixture(); await addFile(f, "extra.dll"); await rejectedWithoutWrite(f, "extra extraction file"); });
test("rejects missing file", async () => {
  const f = await fixture(); await rename(path.join(f.extracted, "app.exe"), path.join(f.outside, "missing-app.exe"));
  await rejectedWithoutWrite(f, "missing extraction file");
});
test("rejects extra empty directory", async () => {
  const f = await fixture(); await mkdir(path.join(f.extracted, "empty")); await rejectedWithoutWrite(f, "unlisted extraction directory");
});
test("rejects an expected filename replaced by a directory", async () => {
  const f = await fixture(); await rename(path.join(f.extracted, "app.exe"), path.join(f.outside, "old-app.exe"));
  await mkdir(path.join(f.extracted, "app.exe")); await rejectedWithoutWrite(f, "unlisted extraction directory");
});
test("rejects changed bytes of the same length", async () => {
  const f = await fixture(); await writeFile(path.join(f.extracted, "app.exe"), "x".repeat(f.candidate.payload[0]!.bytes));
  await rejectedWithoutWrite(f, "hash mismatch");
});
test("rejects extracted case mismatch even on a case-insensitive filesystem", async () => {
  const f = await fixture(); const original = path.join(f.extracted, "app.exe"), temporary = path.join(f.outside, "case-change.exe");
  await rename(original, temporary); await rename(temporary, path.join(f.extracted, "APP.exe"));
  await rejectedWithoutWrite(f, "extra extraction file");
});
// Windows normally cannot create case-colliding siblings; the spelling mismatch above
// is exercised there. This test is explicitly platform-skipped, not catch-and-pass.
if (process.platform === "win32") {
  test.skip("case-colliding sibling names: skipped on Windows case-insensitive fixture filesystem", () => {});
} else {
  test("rejects case-colliding extracted siblings", async () => {
    const f = await fixture(); await addFile(f, "APP.exe"); await rejectedWithoutWrite(f);
  });
}
for (const rootKind of ["equal", "repo assembled", "repo ancestor", "repo descendant", "relative", "dotdot", "trailing separator", "file"] as const) {
  test(`rejects non-independent/noncanonical extracted root: ${rootKind}`, async () => {
    const f = await fixture();
    const root = rootKind === "equal" ? f.repository : rootKind === "repo assembled" ? path.join(f.repository, ASSEMBLED)
      : rootKind === "repo ancestor" ? f.base : rootKind === "repo descendant" ? path.join(f.repository, "metadata")
      : rootKind === "relative" ? "extract" : rootKind === "dotdot" ? `${f.extracted}${path.sep}..${path.sep}extract`
      : rootKind === "trailing separator" ? `${f.extracted}${path.sep}` : path.join(f.repository, CANDIDATE);
    const before = await snapshot(f.base);
    await expect(verifyPortable(f.repository, CANDIDATE, root)).rejects.toThrow();
    expect(await snapshot(f.base)).toBe(before);
  });
}
test("rejects a relative repository root", async () => {
  const f = await fixture(); await expect(verifyPortable("repo", CANDIDATE, f.extracted)).rejects.toThrow("absolute directory path");
});
test("rejects extraction root sibling-prefix disguise under repository", async () => {
  const f = await fixture(); const disguised = path.join(f.repository, "repo-other"); await mkdir(disguised);
  await expect(verifyPortable(f.repository, CANDIDATE, disguised)).rejects.toThrow("independent");
});
test("accepts a real independent sibling with a repository-like string prefix", async () => {
  const f = await fixture(), sibling = path.join(f.base, "repo-other");
  await rename(f.extracted, sibling); f.extracted = sibling;
  const before = await snapshot(f.base);
  expect((await verifyPortable(f.repository, CANDIDATE, f.extracted)).release).toBe("blocked");
  expect(await snapshot(f.base)).toBe(before);
});
if (process.platform === "win32") {
  for (const invalid of [
    "\\\\host\\share\\does-not-exist", "\\\\?\\C:\\does-not-exist", "\\\\.\\C:\\does-not-exist",
    "C:does-not-exist", "\\does-not-exist", "C:/does-not-exist",
  ]) {
    test(`Windows rejects noncanonical extraction root before target read: ${JSON.stringify(invalid)}`, async () => {
      const f = await fixture(), before = await snapshot(f.base);
      // None of these targets needs to exist. A lexical error, rather than ENOENT,
      // proves the unsupported extraction target is rejected before its realpath.
      await expect(verifyPortable(f.repository, CANDIDATE, invalid)).rejects.toThrow("canonical local absolute path");
      expect(await snapshot(f.base)).toBe(before);
    });
  }
}
test("rejects malformed candidate JSON without writes", async () => {
  const f = await fixture(); await writeFile(path.join(f.repository, CANDIDATE), "{malformed"); await rejectedWithoutWrite(f);
});
test("rejects candidate larger than 8 MiB without writes", async () => {
  const f = await fixture(); await writeFile(path.join(f.repository, CANDIDATE), " ".repeat(8 * 1024 * 1024 + 1));
  await rejectedWithoutWrite(f, "8 MiB");
});
test("rejects malformed UTF-8 candidate bytes", async () => {
  const f = await fixture(); await writeFile(path.join(f.repository, CANDIDATE), new Uint8Array([0xff, 0xfe])); await rejectedWithoutWrite(f);
});

// Real links must be created and exercised. In this Windows environment link support
// is expected; no permission errors are caught and counted as success.
test("rejects root directory symlink to an independent extraction", async () => {
  const f = await fixture(), alias = path.join(f.base, "root-symlink");
  await symlink(f.extracted, alias, "dir");
  await expect(verifyPortable(f.repository, CANDIDATE, alias)).rejects.toThrow("redirected");
});
test("rejects extraction through a symlink ancestor", async () => {
  const f = await fixture(), alias = path.join(f.base, "ancestor-symlink");
  await symlink(f.base, alias, "dir");
  await expect(verifyPortable(f.repository, CANDIDATE, path.join(alias, "extract"))).rejects.toThrow("redirected");
});
test("rejects file symlink masquerading as payload", async () => {
  const f = await fixture(), original = path.join(f.extracted, "app.exe"), target = path.join(f.outside, "app.exe");
  await rename(original, target); await symlink(target, original, "file"); await rejectedWithoutWrite(f, "redirected");
});
test("rejects directory symlink inside payload", async () => {
  const f = await fixture(), original = path.join(f.extracted, "assets"), target = path.join(f.outside, "assets");
  await rename(original, target); await symlink(target, original, "dir"); await rejectedWithoutWrite(f, "redirected");
});
if (process.platform === "win32") {
  test("rejects a real Windows junction root", async () => {
    const f = await fixture(), alias = path.join(f.base, "root-junction");
    await symlink(f.extracted, alias, "junction");
    await expect(verifyPortable(f.repository, CANDIDATE, alias)).rejects.toThrow("redirected");
  });
  test("rejects a real Windows junction inside payload", async () => {
    const f = await fixture(), original = path.join(f.extracted, "assets"), target = path.join(f.outside, "assets");
    await rename(original, target); await symlink(target, original, "junction"); await rejectedWithoutWrite(f, "redirected");
  });
} else {
  test.skip("Windows junction root: unsupported on non-Windows platforms", () => {});
  test.skip("Windows junction entry: unsupported on non-Windows platforms", () => {});
}
test("rejects a real hardlinked payload file", async () => {
  const f = await fixture(), original = path.join(f.extracted, "app.exe");
  await link(original, path.join(f.outside, "app-hardlink.exe")); await rejectedWithoutWrite(f, "hard links");
});
test("rejects candidate symlink rather than silently changing the frozen input", async () => {
  const f = await fixture(), original = path.join(f.repository, CANDIDATE), target = path.join(f.repository, "metadata", "real.json");
  await rename(original, target); await symlink(target, original, "file"); await rejectedWithoutWrite(f, "candidate path is redirected");
});
test("rejects a real candidate hardlink (nlink greater than one)", async () => {
  const f = await fixture();
  await link(path.join(f.repository, CANDIDATE), path.join(f.repository, "metadata", "candidate-hardlink.json"));
  await rejectedWithoutWrite(f, "single-linked regular file");
});

async function rejectReadDrift(f: Fixture, onRead: number, mutate: () => Promise<void>, message: string): Promise<void> {
  const nativeFile = Bun.file;
  let reads = 0, mutated = false;
  function observedFile(input: string | URL | ArrayBufferLike | Uint8Array<ArrayBuffer> | number, options?: BlobPropertyBag): ReturnType<typeof Bun.file> {
    const file = typeof input === "number" ? nativeFile(input, options)
      : typeof input === "string" || input instanceof URL ? nativeFile(input, options) : nativeFile(input, options);
    if (String(input) === path.join(f.extracted, "app.exe") && ++reads === onRead) {
      // Test-only mutation after a successful byte read; verifier itself never writes.
      return { arrayBuffer: async () => {
        const raw = await file.arrayBuffer(); await mutate(); mutated = true; return raw;
      } } as ReturnType<typeof Bun.file>;
    }
    return file;
  }
  Bun.file = observedFile;
  try { await expect(verifyPortable(f.repository, CANDIDATE, f.extracted)).rejects.toThrow(message); }
  finally { Bun.file = nativeFile; }
  expect(mutated).toBe(true);
}
test("rechecks raw candidate bytes after payload reads (accidental drift, not an adversarial sandbox)", async () => {
  const f = await fixture();
  await rejectReadDrift(f, 1, () => writeFile(path.join(f.repository, CANDIDATE), `${JSON.stringify(f.candidate)} `), "candidate changed");
});
test("second payload pass rehashes files rather than trusting the first successful read", async () => {
  const f = await fixture();
  await rejectReadDrift(f, 1, () => writeFile(path.join(f.extracted, "app.exe"), "x".repeat(f.candidate.payload[0]!.bytes)), "hash mismatch");
});
test("second directory closure pass catches a newly added file", async () => {
  const f = await fixture();
  await rejectReadDrift(f, 1, () => addFile(f, "added-after-read.dll"), "extra extraction file");
});
test("candidate bytes are also rechecked after the second payload pass", async () => {
  const f = await fixture();
  await rejectReadDrift(f, 2, () => writeFile(path.join(f.repository, CANDIDATE), `${JSON.stringify(f.candidate)} `), "candidate changed");
});
for (const pass of [1, 2]) {
  test(`rejects extraction root replaced by a real redirector during payload pass ${pass}`, async () => {
    const f = await fixture(), target = path.join(f.outside, "moved-extraction");
    // Controlled fixture mutation only; this test does not claim resistance to
    // hostile concurrent changes or that the verifier provides a filesystem sandbox.
    await rejectReadDrift(f, pass, async () => {
      await rename(f.extracted, target);
      await symlink(target, f.extracted, process.platform === "win32" ? "junction" : "dir");
    }, "redirected");
  });
}

const CLI = path.resolve(import.meta.dir, "..", "verify-portable.ts");
function cli(f: Fixture, args: string[]) {
  // Only the verifier CLI is launched; not a product or shell. Native Bun executable.
  return Bun.spawnSync([process.execPath, CLI, ...args], { cwd: f.cwd, stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: 30_000 });
}
for (const pinned of [false, true]) {
  test(`CLI from a different cwd verifies content without writes (pinned: ${pinned})`, async () => {
    const f = await fixture(), before = await snapshot(f.base);
    const expected = sha256(await Bun.file(path.join(f.repository, CANDIDATE)).arrayBuffer());
    const result = cli(f, [f.repository, CANDIDATE, f.extracted, ...(pinned ? [expected] : [])]);
    expect(result.exitCode).toBe(0); expect(result.exitedDueToTimeout).toBe(false); expect(result.stderr.toString()).toBe("");
    expect(JSON.parse(result.stdout.toString())).toEqual({ status: "content-verified", release: "blocked", extractionRoot: f.extracted,
      files: f.candidate.payload.length, candidateSha256: expected });
    expect(await snapshot(f.base)).toBe(before);
  });
}
test("CLI rejects a mismatching expected candidate SHA-256 without writes", async () => {
  const f = await fixture(), before = await snapshot(f.base);
  const result = cli(f, [f.repository, CANDIDATE, f.extracted, "0".repeat(64)]);
  expect(result.exitCode).toBe(1);
  expect(result.stdout.toString()).toBe("");
  expect(JSON.parse(result.stderr.toString())).toMatchObject({ reason: "candidate SHA-256 does not match expectedCandidateSha256", release: "blocked" });
  expect(await snapshot(f.base)).toBe(before);
});
test("CLI rejects malformed expected SHA-256 distinctly from a mismatch", async () => {
  const f = await fixture(), before = await snapshot(f.base);
  const result = cli(f, [f.repository, CANDIDATE, f.extracted, `${"0".repeat(64)} `]);
  expect(result.exitCode).toBe(1);
  expect(result.stdout.toString()).toBe("");
  expect(JSON.parse(result.stderr.toString())).toMatchObject({ reason: "expectedCandidateSha256 must be a 64-hex SHA-256", release: "blocked" });
  expect(await snapshot(f.base)).toBe(before);
});
for (const args of [[], ["only-root"], ["root", "candidate"], ["root", "candidate", "extract", "hash", "extra"]]) {
  test(`CLI rejects wrong argument count ${args.length}, pure JSON error, without writes`, async () => {
    const f = await fixture(), before = await snapshot(f.base), result = cli(f, args);
    expect(result.exitCode).toBe(1); expect(result.stdout.toString()).toBe("");
    expect(JSON.parse(result.stderr.toString())).toMatchObject({ status: "blocked", release: "blocked" });
    expect(await snapshot(f.base)).toBe(before);
  });
}
test("CLI malformed candidate exits 1 with JSON error and no writes", async () => {
  const f = await fixture(); await writeFile(path.join(f.repository, CANDIDATE), "not JSON");
  const before = await snapshot(f.base), result = cli(f, [f.repository, CANDIDATE, f.extracted]);
  expect(result.exitCode).toBe(1); expect(result.stdout.toString()).toBe("");
  expect(JSON.parse(result.stderr.toString())).toMatchObject({ status: "blocked", release: "blocked" });
  expect(await snapshot(f.base)).toBe(before);
});
