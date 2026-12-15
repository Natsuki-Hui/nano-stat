// Read-only cross-check of a pinned prelaunch record and a separately obtained GUI trace.
// Never use paths from the snapshot to select which files or directories to inspect.
import { lstat, realpath } from "node:fs/promises";
import { exact, localAbsolute, need } from "./lib/launch-trace.ts";
import { sameCanonicalPath } from "./lib/paths.ts";
import { disjoint, inspectLaunchPaths, launchPathStamp, readFile, unchanged } from "./verify-launch-paths.ts";

const MAX_SNAPSHOT_BYTES = 256 * 1024;
function pin(value: string, label: string) {
  need(typeof value === "string" && value.length === 64 && /^[a-fA-F0-9]{64}$/.test(value), `${label}: expected a 64-hex SHA-256`);
  return value.toLowerCase();
}
function timestamp(value: unknown, label: string) {
  need(typeof value === "string" && Number.isFinite(Date.parse(value)) && new Date(value).toISOString() === value,
    `snapshot ${label}: expected ISO UTC timestamp with milliseconds`);
  return Date.parse(value);
}
function parseSnapshot(raw: ArrayBuffer, expectedCandidate: string) {
  const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(raw);
  const record = exact(JSON.parse(text), ["status", "release", "startedAt", "finishedAt", "candidateSha256", "files",
    "extractionRoot", "stateRoot", "workingDirectory", "stateEntries", "workingDirectoryEntries", "directories"], "snapshot");
  // Accept only the compact CLI output. Reject ambiguous duplicate keys and lossy number parsing.
  const compact = JSON.stringify(record);
  need(text === compact || text === compact + "\n" || text === compact + "\r\n", "expected a single compact snapshot");
  need(record.status === "prelaunch-snapshot" && record.release === "blocked", "invalid prelaunch snapshot status");
  need(record.stateEntries === 0 && record.workingDirectoryEntries === 0, "snapshot must report empty state and cwd");
  need(record.candidateSha256 === expectedCandidate, "snapshot candidate SHA-256 mismatch");
  const start = timestamp(record.startedAt, "startedAt"), finish = timestamp(record.finishedAt, "finishedAt");
  need(start >= 0 && start <= finish && finish <= Date.now(), "invalid snapshot time order");
  const directories = exact(record.directories, ["extraction", "state", "cwd"], "snapshot directories");
  return { record, directories, finish };
}

export async function verifyLaunchSession(repositoryRoot: string, candidatePath: string, extractionRoot: string,
  stateRoot: string, traceRelativePath: string, snapshotRelativePath: string,
  candidateSha256: string, snapshotSha256: string, traceSha256: string) {
  const candidate = pin(candidateSha256, "candidate"), snapshot = pin(snapshotSha256, "snapshot"), trace = pin(traceSha256, "trace");
  const repository = await realpath(localAbsolute(repositoryRoot, "repositoryRoot"));
  need(sameCanonicalPath(repository, repositoryRoot), "repositoryRoot is redirected");
  const repoStamp = launchPathStamp(await lstat(repository, { bigint: true }));
  const first = await readFile(repository, snapshotRelativePath, "snapshot", MAX_SNAPSHOT_BYTES);
  need(first.sha256 === snapshot, "snapshot SHA-256 mismatch");
  const { record, directories, finish } = parseSnapshot(first.raw, candidate);
  const { result, directories: observed } = await inspectLaunchPaths(repository, candidatePath, extractionRoot, stateRoot, traceRelativePath, { candidate, trace });
  need(result.candidateSha256 === candidate && result.files === record.files, "launch candidate or file count mismatch");
  // Equality is possible because both producers report only millisecond precision.
  need(finish <= result.recordedAtUnixMs && result.recordedAtUnixMs <= Date.now(), "launch time inconsistent with snapshot");
  disjoint(result.workingDirectory, result.extractionRoot, "cwd and extractionRoot");
  disjoint(result.workingDirectory, result.stateRoot, "cwd and stateRoot");
  const ids = new Set<string>();
  for (const [key, field] of [["extraction", "extractionRoot"], ["state", "stateRoot"], ["cwd", "workingDirectory"]] as const) {
    need(record[field] === result[field], `snapshot ${key} path mismatch`);
    const saved = exact(directories[key], ["dev", "ino", "birthtimeNs"], `snapshot ${key}`);
    const current = observed[key];
    need(saved.dev === current.dev && saved.ino === current.ino && saved.birthtimeNs === current.birthtimeNs,
      `snapshot ${key} directory identity mismatch`);
    ids.add(`${current.dev}:${current.ino}`);
  }
  need(ids.size === 3, "snapshot directories must be independent");
  const last = await readFile(repository, snapshotRelativePath, "snapshot", MAX_SNAPSHOT_BYTES);
  need(last.sha256 === snapshot && first.file === last.file, "snapshot changed during verification");
  unchanged(first.stamp, last.stamp, "snapshot");
  need(await realpath(repositoryRoot) === repository, "repositoryRoot changed during verification");
  unchanged(repoStamp, launchPathStamp(await lstat(repository, { bigint: true })), "repositoryRoot");
  return { ...result, status: "snapshot-trace-consistent", snapshotSha256: snapshot, snapshotBytes: first.raw.byteLength,
    snapshotPath: first.file, snapshotFinishedAtUnixMs: finish } as const;
}

if (import.meta.main) {
  try {
    const [repo, candidate, extraction, state, trace, snapshot, candidatePin, snapshotPin, tracePin, ...extra] = Bun.argv.slice(2);
    need(repo && candidate && extraction && state && trace && snapshot && candidatePin && snapshotPin && tracePin && !extra.length,
      "usage: bun tools/verify-launch-session.ts REPO CANDIDATE EXTRACTION STATE TRACE SNAPSHOT CANDIDATE_SHA256 SNAPSHOT_SHA256 TRACE_SHA256");
    console.log(JSON.stringify(await verifyLaunchSession(repo, candidate, extraction, state, trace, snapshot, candidatePin, snapshotPin, tracePin)));
  } catch (error) {
    console.error(JSON.stringify({ status: "blocked", release: "blocked", reason: error instanceof Error ? error.message : String(error) }));
    process.exitCode = 1;
  }
}
