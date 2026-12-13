import { realpath, stat } from "node:fs/promises";
import path from "node:path";

/** Conservative canonical-path comparison: Windows folds ASCII only.
 * JavaScript Unicode lowercasing equates distinct Windows entries such as K and K.
 */
export function sameCanonicalPath(a: string, b: string): boolean {
  const foldAscii = (value: string) => value.replace(/[A-Z]/g, character => character.toLowerCase());
  return process.platform === "win32" ? foldAscii(a) === foldAscii(b) : a === b;
}

/** Resolve a canonical regular file beneath an absolute, existing directory.
 * No I/O is performed on the requested file until its lexical path is validated.
 * This is a read-only path guard, not protection against concurrent filesystem mutation.
 */
export async function resolveContainedFile(root: string, relativePath: string): Promise<string> {
  if (!path.isAbsolute(root) || (process.platform === "win32"
    && !/^(?:[a-z]:[\\/]|[\\/]{2}[^\\/]+[\\/][^\\/]+)/i.test(root))) {
    throw new Error("root must be an absolute directory path");
  }
  const segments = relativePath.split("/");
  if (path.posix.isAbsolute(relativePath) || path.win32.isAbsolute(relativePath)
    || /[\\\x00-\x1f<>:"|?*]/.test(relativePath)
    || segments.some((part) => part === "" || part === "." || part === ".."
      || /[. ]$/.test(part)
      || /^(?:con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\.|$)/i.test(part))) {
    throw new Error("file path must be a canonical forward-slash relative path");
  }
  const canonicalRoot = await realpath(root);
  if (!(await stat(canonicalRoot)).isDirectory()) {
    throw new Error("root must be a directory");
  }
  const canonicalFile = await realpath(path.join(canonicalRoot, ...segments));
  // relative() handles Windows case-insensitivity; namespaced paths avoid mixing
  // C:\... and \\?\C:\... representations returned by filesystem implementations.
  const relative = path.relative(path.toNamespacedPath(canonicalRoot), path.toNamespacedPath(canonicalFile));
  if (relative === "" || relative === ".." || relative.startsWith(`..${path.sep}`)
    || path.isAbsolute(relative)) {
    throw new Error("file resolves outside the canonical root");
  }
  if (!(await stat(canonicalFile)).isFile()) {
    throw new Error("resolved path must be a regular file");
  }
  return canonicalFile;
}
