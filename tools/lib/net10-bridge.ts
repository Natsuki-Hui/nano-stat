import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { FileIdentity } from "../evidence.ts";

// Raw candidate-payload.json from the isolated win-x64 .NET 10.0.16 publish.
// Never take the reference inventory or its digest from the candidate under test.
const manifestHash = "1922efec7455c064978acc76feeed1f7c5d3d8304d7e3a9106f1622843976e45";
type Payload = FileIdentity & { role: string };

function readInventory() {
  const raw = readFileSync(join(import.meta.dir, "net10-bridge-data.json"));
  if (new Bun.CryptoHasher("sha256").update(raw).digest("hex") !== manifestHash) {
    throw new Error("NET10 bridge reference manifest hash mismatch");
  }
  const rows: typeof import("./net10-bridge-data.json") = JSON.parse(raw.toString("utf8"));
  const outputs = rows.filter(row => row.relative.startsWith("lhm-bridge."));
  if (rows.length !== 203 || outputs.length !== 5) throw new Error("invalid NET10 bridge reference inventory");
  return { rows, markers: new Set(outputs.map(row => row.sha256.toLowerCase())),
    expected: new Set(rows.map(row => row.relative)), bytes: raw.byteLength };
}

/** Both callers have validated roles, unique paths, layout and containment.
 * A known bridge build output anywhere in the payload selects this inventory.
 * Common runtime/package DLLs alone cannot distinguish the old bridges. */
export function validateNet10BridgePayload(assembled: string, payload: readonly Payload[], inputs?: readonly FileIdentity[]): void {
  // Read inside the CLI error boundary and recheck on every verification.
  const { rows, markers, expected, bytes: manifestBytes } = readInventory();
  if (!payload.some(file => markers.has(file.sha256.toLowerCase()))) return;

  const actual = new Map(payload.map(file => [file.path.slice(assembled.length + 1), file]));
  for (const { relative, bytes, sha256 } of rows) {
    const file = actual.get(relative);
    if (!file) throw new Error(`NET10 bridge missing: ${relative}`);
    if (file.bytes !== bytes || file.sha256.toUpperCase() !== sha256) {
      throw new Error(`NET10 bridge identity mismatch: ${relative}`);
    }
    if (file.role === "app") throw new Error(`NET10 bridge file cannot be the app: ${relative}`);
  }
  for (const [path, file] of actual) {
    if (expected.has(path)) continue;
    const rootSidecar = !path.includes("/") && (/^lhm-bridge\./i.test(path)
      || (file.role !== "app" && /\.(dll|exe|deps\.json|runtimeconfig(?:\.dev)?\.json)$/i.test(path)));
    if (rootSidecar || markers.has(file.sha256.toLowerCase())) {
      throw new Error(`unexpected NET10 bridge sidecar: ${path}`);
    }
  }
  // Only full evidence binds source inputs. Portable preflight checks content only.
  if (inputs) {
    const manifest = inputs.find(file => file.path === "tools/lib/net10-bridge-data.json");
    if (manifest?.bytes !== manifestBytes || manifest.sha256.toLowerCase() !== manifestHash) {
      throw new Error("NET10 bridge reference missing or changed in source inputs");
    }
  }
}
