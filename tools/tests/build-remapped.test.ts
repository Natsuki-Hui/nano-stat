import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { cargoCommand, checkCargoCapture, checkEnvironment, remapFlags, scanLocations } from "../build-remapped.ts";
import { inspectEmbeddedResources } from "../lib/pe-resources.ts";

const root = "D:\\work tree\\项目";
const home = "C:\\Users\\Example";
const run = "remap-fixture";
const target = `${root}\\native-prototype\\.runtime\\${run}\\target`;
const generated = "NanoStatBuild\\release\\build\\example\\out\\main.rs\0";
const hardware = "NanoStatSrc\\native\\app\\src\\hardware\\fps.rs\0";
const fixture = Buffer.from(generated + hardware + generated);

test("optional remapped command is explicit and leaves defaults unchanged", () => {
  const pkg = JSON.parse(readFileSync(new URL("../../package.json", import.meta.url), "utf8"));
  expect(pkg.scripts["native:build:remapped"]).toBe("bun tools/build-remapped.ts");
  expect(pkg.scripts["native:build"]).toBe("cargo build --release --locked --manifest-path native-prototype/Cargo.toml");
  expect(pkg.scripts["native:test"]).toBe("cargo test --release --locked --manifest-path native-prototype/Cargo.toml");
  expect(pkg.devDependencies).toEqual({ "@types/bun": "1.4.5", typescript: "5.9.3" });
});

test("offline locked capture keeps metadata, release artifacts and default tests separate", () => {
  const common = ["--locked", "--offline", "--manifest-path", "native-prototype/Cargo.toml"];
  expect(cargoCommand("metadata")).toEqual(["cargo", "metadata", "--format-version=1",
    "--filter-platform=x86_64-pc-windows-msvc", ...common]);
  expect(cargoCommand("build")).toEqual(["cargo", "build", "--release", "--message-format=json", ...common]);
  expect(cargoCommand("test")).toEqual(["cargo", "test", "--release", ...common]);
});
const meta = { version: 1, target_directory: target, workspace_members: ["app-id"], resolve: { root: "app-id" } };
const artifact = { reason: "compiler-artifact", profile: { test: false }, package_id: "app-id",
  target: { name: "nanostat-native-prototype" }, executable: `${target}\\release\\nanostat-native-prototype.exe` };
const end = { reason: "build-finished", success: true };
const lines = (...messages: unknown[]) => messages.map(m => JSON.stringify(m)).join("\r\n") + "\r\n";
test("capture returns the exact workspace package ID for license collection", () => {
  expect(checkCargoCapture(JSON.stringify(meta), lines({ reason: "build-script-executed" }, artifact, end), target)).toBe("app-id");
});
test("capture rejects wrong metadata and unrelated outputs", () => {
  for (const change of [{ version: 2 }, { target_directory: root }, { workspace_members: [] }, { resolve: null }]) {
    expect(() => checkCargoCapture(JSON.stringify({ ...meta, ...change }), lines(artifact, end), target)).toThrow();
  }
  for (const change of [{ executable: null }, { package_id: "other" }, { target: { name: "other" } }, { profile: { test: true } }]) {
    expect(() => checkCargoCapture(JSON.stringify(meta), lines({ ...artifact, ...change }, end), target)).toThrow();
  }
});
test("capture rejects empty, truncated, failed, duplicated and concatenated builds", () => {
  for (const log of ["", "{", lines(end), lines(artifact), lines(artifact, { ...end, success: false }),
    lines(artifact, artifact, end), lines(artifact, end, artifact, end)]) {
    expect(() => checkCargoCapture(JSON.stringify(meta), log, target)).toThrow();
  }
});

test("ordinary and verbatim paths stay separate; narrower target wins last", () => {
  expect(remapFlags(root, target)).toEqual([
    `--remap-path-prefix=${root}=NanoStatSrc`, `--remap-path-prefix=\\\\?\\${root}=NanoStatSrc`,
    `--remap-path-prefix=${target}=NanoStatBuild`, `--remap-path-prefix=\\\\?\\${target}=NanoStatBuild`,
  ]);
});
for (const path of ["relative", "\\\\server\\share", "D:\\a=b", "D:\\a\x1fb", "D:\\a\\..\\b"]) {
  test(`reject unsafe prefix ${JSON.stringify(path)}`, () => {
    expect(() => remapFlags(path, path + "\\target")).toThrow();
  });
}
test("refuse target lookalikes or the repository itself", () => {
  for (const path of [root, root + "2\\target"]) expect(() => remapFlags(root, path)).toThrow();
});
test("do not silently replace caller compiler or runner configuration", () => {
  checkEnvironment({ CARGO_HOME: "cache", RUSTUP_HOME: "toolchains" });
  for (const key of ["rustflags", "Cargo_Encoded_Rustflags", "CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR",
    "RUSTC_WORKSPACE_WRAPPER", "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER"]) {
    expect(() => checkEnvironment({ [key]: "override" })).toThrow(key);
  }
});
test("count both Rust path classes without changing input", () => {
  expect(scanLocations(fixture, root, home, run)).toEqual({ generated: 2, hardware: 1 });
  expect(fixture.toString()).toBe(generated + hardware + generated);
});
for (const encoding of ["utf8", "utf16le"] as const) {
  test(`reject local path variants in ${encoding} even with valid aliases`, () => {
    for (const leak of [root, `\\\\?\\${root}`, home.toUpperCase(), home.replaceAll("\\", "/"),
      root.replaceAll("\\", "\\\\"), run.toUpperCase(), ".RuNtiMe"]) {
      const bytes = Buffer.concat([fixture, Buffer.from(leak, encoding)]);
      expect(() => scanLocations(bytes, root, home, run)).toThrow("path remains");
    }
  });
}
test("missing aliases, wrong suffix and unterminated names fail closed", () => {
  for (const text of ["", generated, hardware, generated + hardware.slice(0, -1), generated + hardware.replace(".rs", ".txt")]) {
    expect(() => scanLocations(Buffer.from(text), root, home, run)).toThrow();
  }
});
test("embedded-resource verifier rejects truncated and non-PE inputs", () => {
  const ico = readFileSync(new URL("../../native-prototype/assets/app.ico", import.meta.url));
  const manifest = readFileSync(new URL("../../native-prototype/assets/app.manifest", import.meta.url));
  for (const image of [Buffer.alloc(0), Buffer.alloc(255), Buffer.from("not a PE image")]) {
    expect(() => inspectEmbeddedResources(image, ico, manifest)).toThrow();
  }
  const invalidOffset = Buffer.alloc(256);
  invalidOffset.writeUInt16LE(0x5a4d, 0);
  invalidOffset.writeUInt32LE(0xfffffff0, 60);
  expect(() => inspectEmbeddedResources(invalidOffset, ico, manifest)).toThrow("truncated PE headers");
});
test("CLI rejects arguments before attempting any build", () => {
  const result = Bun.spawnSync([process.execPath, `${import.meta.dir}/../build-remapped.ts`, "--ignored"],
    { stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: 15000 });
  expect(result.exitCode).toBe(1);
  expect(result.stderr.toString()).toContain("no arguments");
});
