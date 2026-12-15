// Review-only bridge build. Never run the outputs or replace the acceptance reference.
import { lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, resolve, win32 } from "node:path";
import { NET10_BUILD_INPUTS, NET10_LOCK, readInventory } from "./lib/net10-bridge.ts";
import { sameCanonicalPath } from "./lib/paths.ts";

const dotnet = "C:\\Program Files\\dotnet\\dotnet.exe";
const sdk = "10.0.405";
const config = '<configuration><packageSources><clear/><add key="local" value="feed"/></packageSources>'
  + '<fallbackPackageFolders><clear/></fallbackPackageFolders></configuration>\n';
const hash = (data: string | Buffer) => new Bun.CryptoHasher("sha256").update(data).digest("hex");
function check(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Error(message);
}

// These hashes identify the actual .nupkg files, NOT NuGet's contentHash values.
export function archivePlan(archives: Record<string, string>) {
  check(hash(JSON.stringify(archives)) === "d8e71fd190d09a37fc44784c48df36a43b2da2b9b9f730024ce1cb247edaef2d",
    "unexpected NET10 archive inventory");
  return Object.entries(archives).map(([id, sha256]) => ({ id, sha256, file: id.replace("/", ".") + ".nupkg" }));
}

export function bridgeArgs(stage: "restore" | "publish", run: string) {
  check(/^[A-Za-z]:\\.+/.test(run) && win32.normalize(run) === run && !/[\x00-\x1f,;=%$]/.test(run),
    "expected local Windows build directory without MSBuild delimiters");
  const options = stage === "restore" ? ["--locked-mode", "--no-http-cache", "--configfile", `${run}\\NuGet.Config`,
    "--packages", `${run}\\cache`] : ["--no-restore"];
  return [stage, `${run}\\src\\lhm-bridge.csproj`, ...options, "--verbosity", "normal",
    "-p:TargetFramework=net10.0", "-p:Configuration=Release", "-p:PublishAot=false", "-p:PublishTrimmed=false",
    "-p:PublishSingleFile=false", "-p:SelfContained=true", "-p:RuntimeIdentifier=win-x64", "-p:RuntimeFrameworkVersion=10.0.16",
    `-p:BaseIntermediateOutputPath=${run}\\obj/`, `-p:MSBuildProjectExtensionsPath=${run}\\obj/`,
    `-p:BaseOutputPath=${run}\\bin/`, `-p:PublishDir=${run}\\publish/`, "-p:RestoreLockedMode=true",
    "-p:UseSharedCompilation=false", "-p:NuGetAudit=false", "-p:Deterministic=true", `-p:PathMap=${run}=/_/bridge`];
}

type Assets = {
  packageFolders: Record<string, unknown>;
  project: { restore: { sources: Record<string, unknown>; restoreLockProperties: { restoreLockedMode: boolean } } };
  libraries: Record<string, { sha512: string }>;
};
type Lock = { dependencies: Record<string, Record<string, { resolved: string; contentHash: string }>> };
export function checkRestore(run: string, assets: Assets, lock: Lock) {
  const { restore } = assets.project;
  check(restore.restoreLockProperties.restoreLockedMode === true, "restore not locked");
  for (const [locations, name] of [[restore.sources, "feed"], [assets.packageFolders, "cache"]] as const) {
    check(Object.keys(locations).length === 1 && Object.hasOwn(locations, `${run}\\${name}`), `unexpected ${name}`);
  }
  const ids = new Set<string>();
  for (const group of Object.values(lock.dependencies)) {
    for (const [name, lib] of Object.entries(group)) {
      const id = `${name}/${lib.resolved}`;
      check(assets.libraries[id]?.sha512 === lib.contentHash, `restore mismatch: ${id}`);
      ids.add(id);
    }
  }
  check(ids.size === 27 && Object.keys(assets.libraries).length === ids.size, "unexpected library count");
}

function file(path: string) {
  check(lstatSync(path).isFile() && sameCanonicalPath(realpathSync(path), path), `redirected file: ${path}`);
  return readFileSync(path);
}
function directory(path: string) {
  check(lstatSync(path).isDirectory() && sameCanonicalPath(realpathSync(path), path), `redirected directory: ${path}`);
}
type Output = { relative: string; bytes: number; sha256: string };
export function checkOutputs(actual: Output[]) {
  const { rows } = readInventory();
  const byName = new Map(actual.map(item => [item.relative, item]));
  check(actual.length === rows.length && byName.size === rows.length, "publish count mismatch");
  const files = rows.map(({ relative, bytes, sha256 }) => {
    const item = byName.get(relative);
    check(item && item.bytes > 0, `publish missing or empty: ${relative}`);
    if (!["lhm-bridge.exe", "lhm-bridge.dll", "lhm-bridge.pdb"].includes(relative)) {
      check(item.sha256 === sha256 && bytes === item.bytes, `unexpected output change: ${relative}`);
    }
    return item;
  });
  const identity = hash(files.map(f => `${f.relative}\t${f.bytes}\t${f.sha256}\n`).join(""));
  return { identity, files };
}

export function inventory(publish: string, root: string) {
  directory(publish);
  return checkOutputs(readdirSync(publish).map(relative => {
    const data = file(resolve(publish, relative));
    if (relative.startsWith("lhm-bridge.")) {
      for (const prefix of [root, root.replaceAll("\\", "/")]) {
        check(!data.includes(prefix) && !data.includes(Buffer.from(prefix, "utf16le")), `repository path in ${relative}`);
      }
    }
    return { relative, bytes: data.length, sha256: hash(data).toUpperCase() };
  }));
}

function build() {
  check(Bun.argv.length === 2, "usage: bun tools/build-bridge.ts (no arguments)");
  check(process.platform === "win32" && process.arch === "x64", "requires Windows x64");
  const root = realpathSync(resolve(import.meta.dir, ".."));
  const runtime = resolve(root, "native-prototype/.runtime");
  const run = resolve(runtime, `bridge-${crypto.randomUUID()}`);
  const git = (...args: string[]) => {
    const result = Bun.spawnSync(["git", "--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false", ...args],
      { cwd: root, stdin: "ignore", stdout: "pipe", stderr: "pipe" });
    check(result.success && !result.stderr.length, `git failed: ${result.stderr}`);
    return result.stdout.toString().trim();
  };
  function snapshot() {
    const revision = git("rev-parse", "HEAD");
    check(sameCanonicalPath(realpathSync(git("rev-parse", "--show-toplevel")), root) && /^[a-f0-9]{40}$/.test(revision)
      && !git("status", "--porcelain=v1", "--untracked-files=all", "-z"), "clean Git checkout required");
    const entries = git("ls-files", "-v", "-z").split("\0").filter(Boolean);
    check(entries.every(e => e.startsWith("H ")) && entries.includes("H tools/build-bridge.ts"), "unexpected Git file flags or tool");
    return revision;
  }
  const revision = snapshot();
  const dotnetSha = hash(file(dotnet));
  check(dotnetSha === "64a0b49be5cce1c90c1d980fc195eb851be503fc6c66a314df5ccfd06308b0cd", "unexpected dotnet host");
  const archives = archivePlan(JSON.parse(file(resolve(root, "tools/lib/net10-archives.json")).toString()));
  const productLock = resolve(root, "native/app/lhm-bridge/packages.lock.json");
  const productLockSha = hash(file(productLock));
  bridgeArgs("restore", run);
  directory(resolve(root, "native-prototype"));
  try { mkdirSync(runtime); } catch (e) { if ((e as NodeJS.ErrnoException).code !== "EEXIST") throw e; }
  directory(runtime);
  mkdirSync(run);
  console.error(`bridge build directory: ${run}`);
  for (const dir of ["src", "feed", "cache", "obj", "bin", "publish", "cli", "temp"]) mkdirSync(resolve(run, dir));
  const write = (name: string, data: Buffer | string) => writeFileSync(resolve(run, name), data, { flag: "wx" });
  const save = (name: string, value: unknown) => write(name, JSON.stringify(value, null, 2) + "\n");
  const inputs = NET10_BUILD_INPUTS.map(input => {
    const copy = "src/" + (input === NET10_LOCK ? "packages.lock.json" : basename(input.path));
    const data = file(resolve(root, input.path));
    check(hash(data) === input.sha256 && data.length === input.bytes, `unexpected source: ${input.path}`);
    write(copy, data);
    return { ...input, copy };
  });
  for (const archive of archives) {
    const raw = file(resolve(homedir(), ".nuget/packages", archive.id, archive.file));
    check(hash(raw) === archive.sha256, `archive mismatch: ${archive.id}`);
    write(`feed/${archive.file}`, raw);
  }
  write("NuGet.Config", config);
  // Do not inherit MSBuild, SDK, NuGet source or output overrides from the shell.
  const env: NodeJS.ProcessEnv = { TEMP: resolve(run, "temp"), TMP: resolve(run, "temp"), DOTNET_CLI_HOME: resolve(run, "cli"),
    DOTNET_CLI_TELEMETRY_OPTOUT: "1", DOTNET_NOLOGO: "1", DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE: "1",
    NUGET_CERT_REVOCATION_MODE: "offline", NUGET_PACKAGES: resolve(run, "cache") };
  for (const key of ["SystemRoot", "WINDIR", "PATH", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "ComSpec"]) {
    if (process.env[key]) env[key] = process.env[key];
  }
  const exec = (args: string[]) => Bun.spawnSync([dotnet, ...args], { cwd: root, env, stdin: "ignore", stdout: "pipe", stderr: "pipe" });
  const version = exec(["--version"]);
  check(version.success && version.stdout.toString().trim() === sdk, `requires SDK ${sdk}`);
  const policy = { release: "blocked", scope: "offline bridge build only", revision };
  save("inputs.json", { ...policy, inputs, productLockSha, archives, dotnet, dotnetSha, sdk, bun: Bun.version, configSha: hash(config) });
  function unchanged(restored: boolean) {
    check(snapshot() === revision && hash(file(productLock)) === productLockSha, "checkout changed");
    check(readdirSync(resolve(run, "src")).length === inputs.length, "unexpected build source");
    check(readdirSync(resolve(run, "feed")).length === archives.length, "unexpected feed entry");
    check(file(resolve(run, "NuGet.Config")).toString() === config, "config changed");
    for (const input of inputs) {
      check(hash(file(resolve(root, input.path))) === input.sha256 && hash(file(resolve(run, input.copy))) === input.sha256,
        `input changed: ${input.path}`);
    }
    for (const a of archives) {
      check(hash(file(resolve(run, "feed", a.file))) === a.sha256 && (!restored || hash(file(resolve(run, "cache", a.id, a.file))) === a.sha256),
        `archive changed: ${a.id}`);
    }
  }
  unchanged(false);
  const stages = [];
  for (const stage of ["restore", "publish"] as const) {
    const args = bridgeArgs(stage, run);
    const start = new Date().toISOString();
    const result = exec(args);
    const record = { args, start, end: new Date().toISOString(), exit: result.exitCode,
      stdoutSha: hash(result.stdout), stderrSha: hash(result.stderr) };
    write(`${stage}.stdout.log`, result.stdout);
    write(`${stage}.stderr.log`, result.stderr);
    save(`${stage}.json`, record);
    check(result.success, `${stage} failed; see ${run}`);
    stages.push(record);
    unchanged(true);
    checkRestore(run, JSON.parse(file(resolve(run, "obj/project.assets.json")).toString()),
      JSON.parse(file(resolve(run, "src/packages.lock.json")).toString()));
  }
  const output = inventory(resolve(run, "publish"), root);
  save("receipt.json", { ...policy, stages, inputsSha: hash(file(resolve(run, "inputs.json"))),
    assetsSha: hash(file(resolve(run, "obj/project.assets.json"))), ...output });
  console.log(JSON.stringify({ ...policy, run, identity: output.identity, count: output.files.length,
    receiptSha: hash(file(resolve(run, "receipt.json"))) }));
}

if (import.meta.main) {
  try { build(); } catch (error) { console.error(error); process.exitCode = 1; }
}
