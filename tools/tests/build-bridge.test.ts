import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { archivePlan, bridgeArgs, checkRestore, checkOutputs } from "../build-bridge.ts";
import { NET10_BUILD_INPUTS, NET10_LOCK, readInventory, REVIEW_ONLY_NET10, validateNet10BridgePayload } from "../lib/net10-bridge.ts";

const run = "C:\\work tree\\项目\\native-prototype\\.runtime\\bridge-abc";
const lock: Parameters<typeof checkRestore>[2] = JSON.parse(readFileSync(new URL("../lib/net10-bridge.lock.json", import.meta.url), "utf8"));
const libraries: Record<string, { sha512: string }> = {};
for (const group of Object.values(lock.dependencies)) {
  for (const [name, lib] of Object.entries(group)) libraries[`${name}/${lib.resolved}`] = { sha512: lib.contentHash };
}
const archives: Record<string, string> = JSON.parse(readFileSync(new URL("../lib/net10-archives.json", import.meta.url), "utf8"));

test("review command uses the independent lock, four original inputs and exactly 27 locked packages plus three packs", () => {
  const pkg = JSON.parse(readFileSync(new URL("../../package.json", import.meta.url), "utf8"));
  expect(pkg.scripts["bridge:build:offline"]).toBe("bun tools/build-bridge.ts");
  expect(NET10_BUILD_INPUTS.map<string>(i => i.path)).toEqual([NET10_LOCK.path,
    ...["BridgeCore.cs", "LhmHardware.cs", "Program.cs", "lhm-bridge.csproj"].map(f => `native/app/lhm-bridge/${f}`)]);
  const plan = archivePlan(archives);
  const packs = ["netcore", "aspnetcore", "windowsdesktop"].map(p => `microsoft.${p}.app.runtime.win-x64/10.0.16`);
  expect(plan.map(a => a.id).sort()).toEqual([...Object.keys(libraries).map(id => id.toLowerCase()), ...packs].sort());
  expect(new Set(plan.map(a => a.file)).size).toBe(30);
  for (const item of plan) {
    expect(item.file).toBe(`${item.id.replace("/", ".")}.nupkg`);
    expect(item.sha256).toMatch(/^[a-f0-9]{64}$/);
  }
});

test("archive pin rejects changed, extra or missing inputs", () => {
  const first = Object.keys(archives)[0]!;
  for (const changed of [{ ...archives, [first]: "0".repeat(64) }, { ...archives, "extra/1": "a".repeat(64) },
    Object.fromEntries(Object.entries(archives).slice(1))]) {
    expect(() => archivePlan(changed)).toThrow("unexpected NET10 archive inventory");
  }
});

test("restore alone gets the isolated feed and cache; deterministic publish must not restore", () => {
  const restore = bridgeArgs("restore", run), publish = bridgeArgs("publish", run);
  const project = `${run}\\src\\lhm-bridge.csproj`;
  expect(restore.slice(0, 8)).toEqual(["restore", project, "--locked-mode", "--no-http-cache", "--configfile",
    `${run}\\NuGet.Config`, "--packages", `${run}\\cache`]);
  expect(publish.slice(0, 3)).toEqual(["publish", project, "--no-restore"]);
  expect(restore.slice(8)).toEqual(publish.slice(3));
  for (const option of ["-p:TargetFramework=net10.0", "-p:PublishAot=false", "-p:PublishTrimmed=false",
    "-p:PublishSingleFile=false", "-p:SelfContained=true", "-p:RuntimeIdentifier=win-x64",
    "-p:RuntimeFrameworkVersion=10.0.16", "-p:RestoreLockedMode=true", "-p:Deterministic=true",
    `-p:PathMap=${run}=/_/bridge`, `-p:BaseIntermediateOutputPath=${run}\\obj/`,
    `-p:PublishDir=${run}\\publish/`]) expect(publish).toContain(option);
  for (const invalid of ["relative\\run", `${run}\\..\\other`, ...[";", "%", "=", ",", "$"].map(c => run + c)]) {
    expect(() => bridgeArgs("restore", invalid)).toThrow("expected local Windows");
  }
});

const assets: Parameters<typeof checkRestore>[1] = { packageFolders: { [`${run}\\cache`]: {} }, libraries,
  project: { restore: { sources: { [`${run}\\feed`]: {} }, restoreLockProperties: { restoreLockedMode: true } } } };
test("restore rejects additional sources, redirected cache and unlocked assets", () => {
  checkRestore(run, assets, lock);
  const extra = structuredClone(assets);
  extra.project.restore.sources["https://example.invalid"] = {};
  expect(() => checkRestore(run, extra, lock)).toThrow("unexpected feed");
  expect(() => checkRestore(run, { ...assets, packageFolders: { "C:\\other\\cache": {} } }, lock)).toThrow("unexpected cache");
  const unlocked = structuredClone(assets);
  unlocked.project.restore.restoreLockProperties.restoreLockedMode = false;
  expect(() => checkRestore(run, unlocked, lock)).toThrow("restore not locked");
});
test("restore checks actual library content hashes and membership", () => {
  const id = Object.keys(libraries)[0]!;
  for (const changed of [{}, { ...libraries, [id]: { sha512: "" } }]) {
    expect(() => checkRestore(run, { ...assets, libraries: changed }, lock)).toThrow("restore mismatch");
  }
  const extra = { ...libraries, "Extra/1": { sha512: "" } };
  expect(() => checkRestore(run, { ...assets, libraries: extra }, lock)).toThrow("unexpected library count");
});

const reference = readInventory().rows.map(({ relative, bytes, sha256 }) => ({ relative, bytes, sha256 }));
for (const [run, dll, pdb, identity] of [
  ["R88", 44032, 36716, "32be0b38440dc70dd65c5c5622192ff49d6de237906cfa645dcfb0928ea69b40"],
  ["R89", 43520, 36512, "4c545af1e34876111113bedf013187d41f56c4f6e7304c56b8766243906ceb8c"],
  ["R90", 43520, 36512, "a676d63048a8558066f8d7082ee764668b9a9026cc336e54398c9122971d3b98"],
  ["R92Partial", 44032, 36752, "0f168e4cc523866d395590d879a24941e70e76c3fc267b8910d0b1f25ca6f84e"],
] as const) {
  test(`review-only NET10 ${run} pins reproduce the recorded tree but cannot enter acceptance`, () => {
    const sizes = { "lhm-bridge.dll": dll, "lhm-bridge.exe": 162304, "lhm-bridge.pdb": pdb };
    const differences: Partial<Record<keyof typeof sizes, string>> = REVIEW_ONLY_NET10[run];
    const rows = reference.map(row => {
      if (!Object.hasOwn(sizes, row.relative)) return row;
      const name = row.relative as keyof typeof sizes;
      const sha256 = differences[name]?.toUpperCase();
      if (!sha256) return row;
      expect(sha256).not.toBe(row.sha256);
      const file = { path: "candidate/assets/review.bin", role: "notice", bytes: sizes[name], sha256 };
      expect(() => validateNet10BridgePayload("candidate", [file])).toThrow(`review-only NET10 bridge output: ${file.path}`);
      return { ...row, bytes: sizes[name], sha256 };
    });
    expect(checkOutputs(rows).identity).toBe(identity);
  });
}
test("inventory uses reference order and allows changes only to the three rebuilt files", () => {
  const baseline = checkOutputs([...reference].reverse());
  expect(baseline.identity).toBe("c4db44314ed471138cf2b7a633f2e2f8c4efd02ef9c683d4575bc6f3e80099f5");
  for (const item of reference) {
    const changed = reference.map(r => r === item ? { ...r, sha256: "0".repeat(64) } : r);
    if (/^lhm-bridge\.(exe|dll|pdb)$/.test(item.relative)) {
      expect(checkOutputs(changed).identity).not.toBe(baseline.identity);
    } else {
      expect(() => checkOutputs(changed)).toThrow(`unexpected output change: ${item.relative}`);
    }
  }
});
test("inventory refuses missing, duplicate, renamed, extra and empty outputs", () => {
  const rest = reference.slice(1);
  for (const rows of [rest, [...rest, rest[0]!], [...reference, rest[0]!]]) {
    expect(() => checkOutputs(rows)).toThrow("publish count mismatch");
  }
  for (const patch of [{ relative: "other.exe" }, { bytes: 0 }]) {
    expect(() => checkOutputs(reference.map(r => r.relative === "lhm-bridge.exe" ? { ...r, ...patch } : r)))
      .toThrow("publish missing or empty: lhm-bridge.exe");
  }
});
