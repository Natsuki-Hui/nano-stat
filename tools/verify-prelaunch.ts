// Snapshot only: never starts a process or creates any directory or trace.
import { lstat, readdir, realpath } from "node:fs/promises";
import { localAbsolute, need } from "./lib/launch-trace.ts";
import { sameCanonicalPath } from "./lib/paths.ts";
import { directory, disjoint, launchPathStamp, unchanged } from "./verify-launch-paths.ts";
import { verifyPortable } from "./verify-portable.ts";

async function snapshot(repository: string, extractionRoot: string, stateRoot: string, workingDirectory: string) {
  const extraction = await directory(repository, extractionRoot);
  const state = await directory(repository, stateRoot);
  const cwd = await directory(repository, workingDirectory);
  disjoint(state.root, extraction.root);
  disjoint(cwd.root, extraction.root, "workingDirectory and extractionRoot");
  disjoint(cwd.root, state.root, "workingDirectory and stateRoot");
  const identities = [extraction, state, cwd].map(({ stamp }) => `${stamp.dev}:${stamp.ino}`);
  need(new Set(identities).size === 3, "prelaunch directories must have distinct filesystem identities");
  // Do not include names or contents of pre-existing entries in diagnostics.
  need((await readdir(state.root)).length === 0, "stateRoot must be empty before launch");
  need((await readdir(cwd.root)).length === 0, "workingDirectory must be empty before launch");
  return { extraction, state, cwd };
}

/** Two observations around a pinned content check, not proof of newness, exclusive
 * ownership, continuous emptiness, runtime isolation or permission to launch. */
export async function verifyPrelaunch(repositoryRoot: string, candidatePath: string, extractionRoot: string,
  stateRoot: string, workingDirectory: string, expectedCandidateSha256: string) {
  need(typeof expectedCandidateSha256 === "string" && expectedCandidateSha256.length > 0, "candidate SHA-256 is required");
  const startedAt = new Date().toISOString();
  const repository = await realpath(localAbsolute(repositoryRoot, "repositoryRoot"));
  need(sameCanonicalPath(repository, repositoryRoot), "repositoryRoot is redirected");
  const repoStamp = launchPathStamp(await lstat(repository, { bigint: true }));
  const before = await snapshot(repository, extractionRoot, stateRoot, workingDirectory);
  const portable = await verifyPortable(repository, candidatePath, extractionRoot, expectedCandidateSha256);
  const after = await snapshot(repository, extractionRoot, stateRoot, workingDirectory);
  for (const key of ["extraction", "state", "cwd"] as const) {
    need(sameCanonicalPath(before[key].root, after[key].root), `${key} path changed during verification`);
    unchanged(before[key].stamp, after[key].stamp, key);
  }
  need(sameCanonicalPath(await realpath(repositoryRoot), repository), "repositoryRoot path changed during verification");
  unchanged(repoStamp, launchPathStamp(await lstat(repository, { bigint: true })), "repositoryRoot");
  return { status: "prelaunch-snapshot", release: "blocked", startedAt, finishedAt: new Date().toISOString(),
    candidateSha256: portable.candidateSha256, files: portable.files, extractionRoot: portable.extractionRoot,
    stateRoot: after.state.root, workingDirectory: after.cwd.root, stateEntries: 0, workingDirectoryEntries: 0,
    directories: { extraction: after.extraction.stamp, state: after.state.stamp, cwd: after.cwd.stamp } } as const;
}

if (import.meta.main) {
  try {
    const [repo, candidate, extraction, state, cwd, pin, ...extra] = Bun.argv.slice(2);
    need(repo && candidate && extraction && state && cwd && pin && extra.length === 0,
      "usage: bun tools/verify-prelaunch.ts ABSOLUTE_REPO_ROOT RELATIVE_CANDIDATE_JSON ABSOLUTE_EXTRACTED_ROOT ABSOLUTE_EMPTY_STATE_ROOT ABSOLUTE_EMPTY_CWD EXPECTED_CANDIDATE_SHA256");
    console.log(JSON.stringify(await verifyPrelaunch(repo, candidate, extraction, state, cwd, pin)));
  } catch (error) {
    console.error(JSON.stringify({ status: "blocked", release: "blocked", reason: error instanceof Error ? error.message : String(error) }));
    process.exitCode = 1;
  }
}
