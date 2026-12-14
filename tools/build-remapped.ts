// Optional Windows build experiment. Never run the application or assemble a release.
import { lstatSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { resolve, win32 } from "node:path";
import { type FileIdentity, validateTrackedInputs, verifyIdentities } from "./evidence.ts";
import { resolveContainedFile, sameCanonicalPath } from "./lib/paths.ts";
import { inspectEmbeddedResources } from "./lib/pe-resources.ts";

function check(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Error(message);
}

export function remapFlags(root: string, target: string): string[] {
  const flags: string[] = [];
  // rustc uses the last matching prefix. Cargo's OUT_DIR sits below root;
  // the hardware adapter also emits canonical Windows verbatim paths.
  for (const [path, label] of [[root, "NanoStatSrc"], [target, "NanoStatBuild"]] as const) {
    check(/^[a-z]:\\.+/i.test(path) && !/[\x00-\x1f=]/.test(path) && win32.normalize(path) === path,
      "expected a normalized local Windows directory");
    for (const prefix of ["", "\\\\?\\"]) flags.push(`--remap-path-prefix=${prefix}${path}=${label}`);
  }
  check(target.startsWith(root + "\\"), "target must be under repository root");
  return flags;
}

export function checkEnvironment(env: NodeJS.ProcessEnv) {
  for (const key of Object.keys(env)) {
    check(!/^(?:RUSTFLAGS|RUSTC(?:_WRAPPER|_WORKSPACE_WRAPPER)?|CARGO_(?:ENCODED_RUSTFLAGS|TARGET_DIR|BUILD_(?:TARGET|TARGET_DIR|BUILD_DIR|RUSTFLAGS|RUSTC.*)|TARGET_.+_(?:RUSTFLAGS|RUNNER)))$/i.test(key),
      `unexpected build override: ${key}`);
  }
}

export function scanLocations(bytes: Buffer, root: string, home: string, run: string) {
  // Fold only ASCII, without converting arbitrary binary data to a Unicode string.
  const folded = Buffer.from(bytes);
  for (let i = 0; i < folded.length; i++) {
    const b = folded[i]!;
    if (b >= 65 && b <= 90) folded[i] = b + 32;
  }
  for (const [key, value] of Object.entries({ root, home, run, runtime: ".runtime" })) {
    check(value.length > 0, `missing ${key} prefix`);
    const lower = value.replace(/[A-Z]/g, c => c.toLowerCase());
    for (const form of new Set([lower, lower.replaceAll("\\", "/"), lower.replaceAll("\\", "\\\\")])) {
      for (const encoding of ["utf8", "utf16le"] as const) {
        check(!folded.includes(Buffer.from(form, encoding)), `local ${key} path remains in EXE`);
      }
    }
  }
  const count = (prefix: string) => {
    let hits = 0;
    for (let start = bytes.indexOf(prefix); start >= 0; start = bytes.indexOf(prefix, start + prefix.length)) {
      const end = bytes.indexOf(0, start);
      check(end > start && bytes.toString("utf8", end - 3, end) === ".rs", "unexpected mapped location");
      hits++;
    }
    check(hits > 0, `missing mapped locations: ${prefix}`);
    return hits;
  };
  return { generated: count("NanoStatBuild\\release\\build\\"), hardware: count("NanoStatSrc\\native\\app\\src\\hardware\\") };
}

function directory(path: string) {
  check(lstatSync(path).isDirectory() && sameCanonicalPath(realpathSync(path), path), `redirected directory: ${path}`);
}

type Stage = "metadata" | "build" | "test";
export function cargoCommand(stage: Stage) {
  const options = stage === "metadata"
    ? ["--format-version=1", "--filter-platform=x86_64-pc-windows-msvc"] : ["--release"];
  if (stage === "build") options.push("--message-format=json");
  return ["cargo", stage, ...options, "--locked", "--offline", "--manifest-path", "native-prototype/Cargo.toml"];
}

// Early capture checks only. The license collector validates the complete artifact graph.
export function checkCargoCapture(metadata: string, jsonl: string, target: string): string {
  const meta = JSON.parse(metadata);
  const id = meta.resolve?.root;
  check(meta.version === 1 && meta.target_directory === target, "unexpected Cargo metadata version or target");
  check(typeof id === "string" && id.length > 0 && Array.isArray(meta.workspace_members)
    && meta.workspace_members.includes(id), "missing Cargo workspace root package");
  const exe = win32.join(target, "release", "nanostat-native-prototype.exe");
  let app = false, finished = false;
  for (const line of jsonl.split(/\r?\n/)) {
    if (!line.trim()) continue;
    check(!finished, "messages after build-finished");
    const message = JSON.parse(line);
    if (message.reason === "build-finished") {
      check(message.success === true, "unsuccessful build-finished");
      finished = true;
    } else if (message.reason === "compiler-artifact") {
      check(message.profile?.test === false, "test or unknown profile in build log");
      if (message.executable === exe) {
        check(!app && message.package_id === id && message.target?.name === "nanostat-native-prototype",
          "ambiguous or mismatched release executable");
        app = true;
      }
    }
  }
  check(app && finished, "missing release executable or build-finished");
  return id;
}

async function build() {
  check(Bun.argv.length === 2, "usage: bun tools/build-remapped.ts (no arguments)");
  check(process.platform === "win32" && process.arch === "x64", "requires Windows x64");
  checkEnvironment(process.env);
  const root = realpathSync(resolve(import.meta.dir, ".."));
  const run = `remap-${crypto.randomUUID()}`;
  const out = `native-prototype/.runtime/${run}`;
  const target = resolve(root, out, "target");
  const flags = remapFlags(root, target);
  const env = { ...process.env, CARGO_TARGET_DIR: target, CARGO_NET_OFFLINE: "true", CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") };
  const exec = (argv: string[]) => Bun.spawnSync(argv, { cwd: root, env, stdin: "ignore", stdout: "pipe", stderr: "pipe" });
  function query(...argv: string[]) {
    const result = exec(argv);
    check(result.success && !result.stderr.length, `${argv[0]} query failed: ${result.stderr.toString()}`);
    return result.stdout.toString("utf8");
  }
  const git = (...args: string[]) => query("git", "--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false", ...args);
  function snapshot() {
    check(sameCanonicalPath(realpathSync(git("rev-parse", "--show-toplevel").trim()), root), "wrong repository");
    const revision = git("rev-parse", "HEAD").trim();
    check(/^[0-9a-f]{40}$/.test(revision) && git("status", "--porcelain=v1", "--untracked-files=all", "-z") === "", "clean Git checkout required");
    const listing = git("ls-files", "-v", "-z");
    check(listing.split("\0").includes("H tools/build-remapped.ts"), "build tool must be tracked");
    return { revision, listing };
  }
  const before = snapshot();
  async function identity(path: string) {
    const actual = await resolveContainedFile(root, path);
    check(sameCanonicalPath(actual, resolve(root, path)), `redirected file: ${path}`);
    const bytes = readFileSync(actual);
    return { path, bytes: bytes.length, sha256: new Bun.CryptoHasher("sha256").update(bytes).digest("hex") };
  }
  const inputs: FileIdentity[] = [];
  for (const item of before.listing.split("\0").filter(Boolean)) {
    check(item.startsWith("H "), "unsupported Git file flags");
    inputs.push(await identity(item.slice(2)));
  }
  validateTrackedInputs(before.listing, inputs);
  const tools = { bun: Bun.version, rustc: query("rustc", "-Vv").trim(), cargo: query("cargo", "-V").trim() };
  check(/^host: x86_64-pc-windows-msvc\r?$/m.test(tools.rustc), "requires Windows x64 MSVC rustc");
  directory(resolve(root, "native-prototype"));
  const runtime = resolve(root, "native-prototype/.runtime");
  try { mkdirSync(runtime); } catch (e) { if ((e as NodeJS.ErrnoException).code !== "EEXIST") throw e; }
  directory(runtime);
  mkdirSync(resolve(root, out));
  mkdirSync(target);
  console.error(`build directory: ${out}`);
  const write = (name: string, data: string | Buffer) => writeFileSync(resolve(root, out, name), data, { flag: "wx" });
  const save = (name: string, data: unknown) => write(name, JSON.stringify(data, null, 2) + "\n");
  const policy = { release: "blocked", scope: "build and default tests only" };
  save("inputs.json", { ...policy, revision: before.revision, inputs, tools, flags, target });
  const artifacts = [await identity(`${out}/inputs.json`)];
  async function unchanged() {
    const after = snapshot();
    check(after.revision === before.revision && after.listing === before.listing, "source changed");
    await verifyIdentities(root, inputs);
  }
  const app = `${out}/target/release/nanostat-native-prototype.exe`;
  let metadata = "", appPackageId = "";
  for (const stage of ["metadata", "build", "test"] as const) {
    await unchanged();
    const argv = cargoCommand(stage);
    const start = new Date().toISOString();
    const result = exec(argv);
    const end = new Date().toISOString();
    for (const stream of ["stdout", "stderr"] as const) {
      const log = `${stage}.${stream}.log`;
      write(log, result[stream]);
      artifacts.push(await identity(`${out}/${log}`));
    }
    save(`${stage}.json`, { argv, start, end, exit: result.exitCode, signal: result.signalCode });
    artifacts.push(await identity(`${out}/${stage}.json`));
    check(result.success, `cargo ${stage} failed; see ${out}`);
    if (stage === "metadata") metadata = result.stdout.toString("utf8");
    if (stage === "build") {
      appPackageId = checkCargoCapture(metadata, result.stdout.toString("utf8"), target);
      artifacts.push(await identity(app));
    }
  }
  await unchanged();
  const appBytes = readFileSync(resolve(root, app));
  const resources = inspectEmbeddedResources(appBytes,
    readFileSync(resolve(root, "native-prototype/assets/app.ico")),
    readFileSync(resolve(root, "native-prototype/assets/app.manifest")));
  save("resources.json", resources);
  artifacts.push(await identity(`${out}/resources.json`));
  await verifyIdentities(root, artifacts);
  const locations = scanLocations(appBytes, root, homedir(), run);
  save("receipt.json", { ...policy, revision: before.revision, artifacts, locations, appPackageId });
  console.log(JSON.stringify({ ...policy, receipt: await identity(`${out}/receipt.json`), locations }));
}

if (import.meta.main) {
  build().catch(error => { console.error(error); process.exitCode = 1; });
}
