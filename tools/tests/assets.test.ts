import { afterAll, describe, expect, test } from "bun:test";
import { mkdir, mkdtemp, readFile, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { resolveContainedFile } from "../lib/paths.ts";
import { verifyAssets, verifyBridgeLicenseSources, verifyFile, verifyLicenseSources } from "../verify-assets.ts";

// Own only this freshly generated system-temp directory. Never use repository
// assets as fixtures and never launch binaries, GUI, sensors, drivers or ETW.
const tempParent = await realpath(tmpdir());
const temp = await mkdtemp(path.join(tempParent, "nanostat-assets-"));
afterAll(async () => {
  if (path.dirname(temp) !== tempParent || !path.basename(temp).startsWith("nanostat-assets-")) {
    throw new Error("refusing cleanup outside the owned temporary fixture");
  }
  await rm(temp, { recursive: true, force: true });
});
const root = path.join(temp, "root");
const sibling = path.join(temp, "root-sibling");
await mkdir(path.join(root, "sub"), { recursive: true });
await mkdir(sibling);
await writeFile(path.join(root, "sub", "fixture.txt"), "abc");
await writeFile(path.join(root, "empty.txt"), "");
await writeFile(path.join(sibling, "outside.txt"), "outside");
const ABC_HASH = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";

let linkSkipReason = "";
try {
  await symlink(path.join(root, "sub", "fixture.txt"), path.join(root, "internal-link.txt"), "file");
  await symlink(path.join(sibling, "outside.txt"), path.join(root, "external-link.txt"), "file");
  await symlink(sibling, path.join(root, "external-dir"), process.platform === "win32" ? "junction" : "dir");
  await symlink(root, path.join(temp, "root-alias"), process.platform === "win32" ? "junction" : "dir");
} catch (error) {
  const code = (error as NodeJS.ErrnoException).code;
  if (!code || !["EPERM", "EACCES", "ENOSYS", "ENOTSUP"].includes(code)) throw error;
  linkSkipReason = `${code}: symlink permissions/capability unavailable`;
  console.warn(`SKIP symlink tests: ${linkSkipReason}`);
}
const symlinkTest = test.skipIf(linkSkipReason !== "");

describe("resolveContainedFile", () => {
  test("accepts canonical forward slash path and returns a real regular file", async () => {
    expect(await resolveContainedFile(root, "sub/fixture.txt")).toBe(await realpath(path.join(root, "sub", "fixture.txt")));
  });
  test("rejects missing files and directories", async () => {
    await expect(resolveContainedFile(root, "missing.txt")).rejects.toThrow();
    await expect(resolveContainedFile(root, "sub")).rejects.toThrow("regular file");
  });
  test("requires an existing absolute directory root", async () => {
    await expect(resolveContainedFile(".", "sub/fixture.txt")).rejects.toThrow("absolute directory");
    await expect(resolveContainedFile("relative/root", "sub/fixture.txt")).rejects.toThrow("absolute directory");
    await expect(resolveContainedFile(path.join(root, "missing"), "file.txt")).rejects.toThrow();
    await expect(resolveContainedFile(path.join(root, "empty.txt"), "file.txt")).rejects.toThrow("directory");
  });
  for (const input of [
    "", ".", "..", "../root-sibling/outside.txt", "sub/../empty.txt", "sub/./fixture.txt",
    "sub//fixture.txt", "sub/", "/absolute/file", "C:/absolute/file", "C:drive-relative",
    "//server/share/file", "\\\\server\\share\\file", "sub\\fixture.txt", "sub/fixture.txt:stream",
    "nul", "sub/CON.txt", "sub/file.", "sub/file ", "sub/fi\u0000le", "file:///outside.txt",
  ]) {
    test(`rejects noncanonical path ${JSON.stringify(input)}`, async () => {
      await expect(resolveContainedFile(root, input)).rejects.toThrow("canonical forward-slash");
    });
  }
  test.skipIf(process.platform !== "win32")("Windows comparison tolerates path case differences", async () => {
    const resolved = await resolveContainedFile(root.toUpperCase(), "SUB/FIXTURE.TXT");
    expect(await readFile(resolved, "utf8")).toBe("abc");
  });
  symlinkTest("allows internal file symlink (SKIP when symlink permission unavailable)", async () => {
    expect(await resolveContainedFile(root, "internal-link.txt")).toBe(await realpath(path.join(root, "sub", "fixture.txt")));
  });
  symlinkTest("rejects external file symlink despite shared root prefix (SKIP when unavailable)", async () => {
    await expect(resolveContainedFile(root, "external-link.txt")).rejects.toThrow("outside");
  });
  symlinkTest("rejects directory junction/symlink escape (SKIP when unavailable)", async () => {
    await expect(resolveContainedFile(root, "external-dir/outside.txt")).rejects.toThrow("outside");
  });
  symlinkTest("canonicalizes the root alias too (SKIP when unavailable)", async () => {
    expect(await resolveContainedFile(path.join(temp, "root-alias"), "sub/fixture.txt"))
      .toBe(await realpath(path.join(root, "sub", "fixture.txt")));
  });
});

describe("read-only asset verification", () => {
  test("computes and matches SHA256 without executing or changing bytes", async () => {
    const before = await readFile(path.join(root, "sub", "fixture.txt"));
    const result = await verifyFile(root, "sub/fixture.txt", ABC_HASH.toLowerCase());
    expect(result.sha256).toBe(ABC_HASH);
    expect(result.bytes).toBe(3);
    expect(await readFile(path.join(root, "sub", "fixture.txt"))).toEqual(before);
  });
  test("rejects wrong/malformed hashes, empty and missing assets", async () => {
    await expect(verifyFile(root, "sub/fixture.txt", "0".repeat(64))).rejects.toThrow("SHA256 mismatch");
    await expect(verifyFile(root, "sub/fixture.txt", "invalid")).rejects.toThrow("64 hexadecimal");
    await expect(verifyFile(root, "empty.txt")).rejects.toThrow("empty asset");
    await expect(verifyFile(root, "missing.exe")).rejects.toThrow();
  });
  test("missing repository inputs cannot pass or authorize release", async () => {
    const report = await verifyAssets(root);
    expect(report.ok).toBe(false);
    expect(report.release).toBe("blocked");
    expect(report.checks.every((item) => !item.ok)).toBe(true);
    expect(report.checks.some((item) => item.path === "native/app/lhm-bridge.exe")).toBe(true);
    expect(report.checks.some((item) => item.path === "tools/lib/net10-bridge.lock.json")).toBe(true);
  });
});

async function licenseFixture() {
  const fixture = await mkdtemp(path.join(temp, "licenses-"));
  const licenses = path.join(fixture, "native-prototype", "licenses");
  await mkdir(licenses, { recursive: true });
  const inputs = ["Slint-Royalty-free-2.0.md", "Lucide-LICENSE.txt", "Noto-Sans-SC-OFL.txt", "NanoStat-MIT.txt", "OFL-1.1.txt", "FONT-ATTRIBUTION.txt"].map((file) => ({
    file, component: "fixture", version: "1.0.0", source: "https://example.invalid/fixture",
    acquisition: "Synthetic test fixture, not production license text", sha256: ABC_HASH,
  }));
  for (const entry of inputs) await writeFile(path.join(licenses, entry.file), "abc");
  const manifest = { schema_version: 1, recorded_on: "2026-12-12", scope: "test only", inputs, remaining: ["audit pending"] };
  const save = async (value: unknown = manifest) => writeFile(path.join(licenses, "SOURCES.json"), JSON.stringify(value));
  await save();
  return { fixture, licenses, manifest, save };
}

async function bridgeLicenseFixture() {
  const fixture = await mkdtemp(path.join(temp, "bridge-licenses-"));
  const bridgeRoot = path.join(fixture, "native-prototype", "licenses", "bridge-materials");
  const files = [
    "hidsharp/2.6.4/LICENSE.txt",
    "hidsharp/2.6.4/hidsharp.nuspec",
    "runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/LICENSE.TXT",
    "runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/THIRD-PARTY-NOTICES.TXT",
    "runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/runtime.win-x64.microsoft.dotnet.ilcompiler.nuspec",
  ];
  const bytes = Buffer.from("Synthetic bridge license input\n");
  const hash = new Bun.CryptoHasher("sha256").update(bytes).digest("hex").toUpperCase();
  for (const relative of files) {
    await mkdir(path.dirname(path.join(bridgeRoot, relative)), { recursive: true });
    await writeFile(path.join(bridgeRoot, relative), bytes);
  }
  const manifest = {
    schemaVersion: 1, scope: "test only", status: "review-only-blocked", sourceRevision: "a".repeat(40),
    entries: files.map((relative, index) => ({ packageId: index < 2 ? "HidSharp" : "Runtime", version: "1.0.0",
      path: relative, bytes: bytes.length, sha256: hash, source: "cache:fixture", cachedPackageSHA256: "b".repeat(64) })),
    notVerified: ["synthetic fixture"],
  };
  const save = async (value: unknown = manifest) => writeFile(path.join(bridgeRoot, "SOURCES.json"), JSON.stringify(value));
  await save();
  return { fixture, manifest, save };
}

describe("license source manifest", () => {
  for (const required of ["OFL-1.1.txt", "FONT-ATTRIBUTION.txt"]) {
    test(`new font requires its own ${required}, not only the legacy notice`, async () => {
      const { fixture, manifest, save } = await licenseFixture();
      manifest.inputs = manifest.inputs.filter(entry => entry.file !== required);
      await save();
      await expect(verifyLicenseSources(fixture)).rejects.toThrow(`missing required input ${required}`);
    });
  }
  test("new font integrity is pinned rather than accepting any nonempty font", async () => {
    const fixture = await mkdtemp(path.join(temp, "font-"));
    const fonts = path.join(fixture, "native-prototype", "ui", "fonts");
    await mkdir(fonts, { recursive: true });
    await writeFile(path.join(fonts, "nanostat-sans-bold.ttf"), "not the baseline");
    const report = await verifyAssets(fixture);
    const font = report.checks.find(item => item.path.endsWith("nanostat-sans-bold.ttf"));
    expect(font?.ok).toBe(false);
    expect(font?.error).toContain("SHA256 mismatch");
    expect(report.release).toBe("blocked");
  });
  test("reads current fields and verifies every recorded hash, including added entries", async () => {
    const { fixture, licenses, manifest, save } = await licenseFixture();
    manifest.inputs.push({ ...manifest.inputs[0]!, file: "extra.txt" });
    await writeFile(path.join(licenses, "extra.txt"), "abc");
    await save();
    expect(await verifyLicenseSources(fixture)).toHaveLength(7);
  });
  test("does not accept a missing required entry", async () => {
    const { fixture, manifest, save } = await licenseFixture();
    manifest.inputs.pop();
    await save();
    await expect(verifyLicenseSources(fixture)).rejects.toThrow("missing required input");
  });
  test("detects changed license bytes", async () => {
    const { fixture, licenses } = await licenseFixture();
    await writeFile(path.join(licenses, "Lucide-LICENSE.txt"), "changed");
    await expect(verifyLicenseSources(fixture)).rejects.toThrow("SHA256 mismatch");
  });
  test("does not replace missing license content with a passing record", async () => {
    const { fixture, manifest, save } = await licenseFixture();
    manifest.inputs.push({ ...manifest.inputs[0]!, file: "absent.txt" });
    await save();
    await expect(verifyLicenseSources(fixture)).rejects.toThrow();
  });
  for (const value of [{}, { schema_version: 2, inputs: [] }, { schema_version: 1, inputs: [] }]) {
    test(`rejects invalid schema ${JSON.stringify(value)}`, async () => {
      const { fixture, save } = await licenseFixture();
      await save(value);
      await expect(verifyLicenseSources(fixture)).rejects.toThrow("schema_version");
    });
  }
  test("rejects incomplete metadata", async () => {
    const { fixture, manifest, save } = await licenseFixture();
    manifest.inputs[0]!.acquisition = "";
    await save();
    await expect(verifyLicenseSources(fixture)).rejects.toThrow("acquisition");
  });
  test("rejects malformed hash", async () => {
    const { fixture, manifest, save } = await licenseFixture();
    manifest.inputs[0]!.sha256 = "not-a-hash";
    await save();
    await expect(verifyLicenseSources(fixture)).rejects.toThrow("64 hexadecimal");
  });
  test("rejects duplicate filenames ignoring case", async () => {
    const { fixture, manifest, save } = await licenseFixture();
    manifest.inputs.push({ ...manifest.inputs[0]!, file: manifest.inputs[0]!.file.toUpperCase() });
    await save();
    await expect(verifyLicenseSources(fixture)).rejects.toThrow("duplicate file");
  });
  test("rejects manifest path traversal", async () => {
    const { fixture, manifest, save } = await licenseFixture();
    manifest.inputs[0]!.file = "../outside.txt";
    await save();
    await expect(verifyLicenseSources(fixture)).rejects.toThrow("basename");
  });
});

describe(".NET 10 review inputs (not packaged notices)", () => {
  const files = [
    "net10-hostpack/REVIEW.json", "net10-hostpack/Microsoft.NETCore.App.Host.win-x64.nuspec",
    ...["REVIEW.json", "MS-RESOURCES.json", "MONO-REVIEW.json", "MONO-GNU-REVIEW.json"]
      .map(name => `net10-dependencies/${name}`),
    ...["BlackSharp-MPL", "DiskInfoToolkit-NOTICES", "DiskInfoToolkit-RAMSPDToolkit-MPL",
      "Info-ZIP-UnZip-5.50-LICENSE", "LibreHardwareMonitor-MPL", "LibreHardwareMonitor-NOTICES",
      "Mono-PATENTS-at-5.8.0.127", "Mono-Repository-LICENSE-at-5.8.0.127",
      "dotnet-MIT", "dotnet-NOTICES", "runtime-MIT", "runtime-NOTICES"]
      .map(name => `net10-dependencies/originals/${name}.txt`),
  ].map(name => `native-prototype/licenses/${name}`);

  test("reports each missing review input exactly once", async () => {
    const report = await verifyAssets(root);
    const failed = report.checks.filter(item => !item.ok && files.includes(item.path));
    expect(failed.map(item => item.path).sort()).toEqual([...files].sort());
  });
  test("rejects changed originals and substituted review records independently", async () => {
    const fixture = await mkdtemp(path.join(temp, "net10-review-"));
    for (const file of files) {
      const target = path.join(fixture, file);
      await mkdir(path.dirname(target), { recursive: true });
      await writeFile(target, file.endsWith(".json") ? '{"release":"approved"}' : "substituted");
    }
    const report = await verifyAssets(fixture);
    const drift = report.checks.filter(item => !item.ok && item.error?.includes("SHA256 mismatch"));
    expect(drift.map(item => item.path).sort()).toEqual([...files].sort());
    expect(report.release).toBe("blocked");
  });
});

describe("bridge license source manifest", () => {
  test("verifies every exact bridge-material file and recorded byte count", async () => {
    const { fixture } = await bridgeLicenseFixture();
    const evidence = await verifyBridgeLicenseSources(fixture);
    expect(evidence).toHaveLength(5);
    expect(evidence[0]?.path).toBe("native-prototype/licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt");
  });
  test("rejects bridge hash drift, duplicate paths and traversal", async () => {
    const { fixture, manifest, save } = await bridgeLicenseFixture();
    manifest.entries[0]!.sha256 = "c".repeat(64);
    await save();
    await expect(verifyBridgeLicenseSources(fixture)).rejects.toThrow("SHA256 mismatch");
    manifest.entries[0]!.sha256 = new Bun.CryptoHasher("sha256").update("Synthetic bridge license input\n").digest("hex");
    manifest.entries.push({ ...manifest.entries[0]! });
    await save();
    await expect(verifyBridgeLicenseSources(fixture)).rejects.toThrow("duplicate path");
    manifest.entries = [manifest.entries[0]!];
    manifest.entries[0]!.path = "../outside.txt";
    await save();
    await expect(verifyBridgeLicenseSources(fixture)).rejects.toThrow("canonical and contained");
  });
  test("rejects byte-count drift and omission of a required package record", async () => {
    const { fixture, manifest, save } = await bridgeLicenseFixture();
    manifest.entries[0]!.bytes++;
    await save();
    await expect(verifyBridgeLicenseSources(fixture)).rejects.toThrow("byte count mismatch");
    manifest.entries[0]!.bytes--;
    manifest.entries = manifest.entries.slice(1);
    await save();
    await expect(verifyBridgeLicenseSources(fixture)).rejects.toThrow("missing required path");
  });
  test("rejects malformed metadata and hash fields", async () => {
    const { fixture, manifest, save } = await bridgeLicenseFixture();
    manifest.entries[0]!.cachedPackageSHA256 = "bad";
    await save();
    await expect(verifyBridgeLicenseSources(fixture)).rejects.toThrow("64 hexadecimal");
    manifest.entries[0]!.cachedPackageSHA256 = "b".repeat(64);
    manifest.entries[0]!.bytes = 0;
    await save();
    await expect(verifyBridgeLicenseSources(fixture)).rejects.toThrow("positive byte count");
    manifest.entries[0]!.bytes = Buffer.byteLength("Synthetic bridge license input\n");
    manifest.sourceRevision = "not-a-commit";
    await save();
    await expect(verifyBridgeLicenseSources(fixture)).rejects.toThrow("40-character hexadecimal commit");
  });
});
