import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { checkEnvironment, remapFlags, scanLocations } from "../build-remapped.ts";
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
