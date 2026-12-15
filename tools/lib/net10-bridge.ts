import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { FileIdentity } from "../evidence.ts";

// Raw candidate-payload.json from the isolated win-x64 .NET 10.0.16 publish.
// Never take the reference inventory or its digest from the candidate under test.
const manifestHash = "1922efec7455c064978acc76feeed1f7c5d3d8304d7e3a9106f1622843976e45";
type Payload = FileIdentity & { role: string };

// Isolated R20 publish: unchanged source/project, CLI profile overrides and a
// separately generated net10.0 lock. The product's net8.0 lock is not this input.
export const NET10_LOCK = { path: "tools/lib/net10-bridge.lock.json", bytes: 14198,
  sha256: "515287f65de52ab682e31d3839de077ae0a796c898b661231b20f78f3bf924e5" } as const;
export const NET10_BUILD_INPUTS = [
  NET10_LOCK,
  { path: "native/app/lhm-bridge/BridgeCore.cs", bytes: 14751,
    sha256: "ef687759960b0cf557389612fa73e29405f4d446897da06bdbdad150c84751b5" },
  { path: "native/app/lhm-bridge/LhmHardware.cs", bytes: 3119,
    sha256: "35b6581fe22a24ce66c4c1145682f7dac3ac686296135ee2562417a5542cf419" },
  { path: "native/app/lhm-bridge/Program.cs", bytes: 1650,
    sha256: "6c09f81886b4ce20ff39b67951c4c7d83c767bacec9f8b6b653a53ed012f0543" },
  { path: "native/app/lhm-bridge/lhm-bridge.csproj", bytes: 1368,
    sha256: "ed63a5049ca6ab545997c9a9e1e665aebcaab01a05dd9173d98a6bf932621749" },
] as const;

// Separate from the 203 publish outputs. See net10-hostpack/REVIEW.json and
// the sealed runtime materials 0004 (HidSharp), 0052 and 0053 (.NET 10.0.16).
export const NET10_NOTICES = [
  { path: "licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt", bytes: 10784,
    sha256: "b065e07179f06490c96bf946e73f821086b2f29efde395f092aea69a907eae16" },
  { path: "licenses/net10-hostpack/LICENSE.TXT", bytes: 1139,
    sha256: "d7a68596ab69b06f51ca278a6545148e4269a9381c26d597c13df5d88e08cf5b" },
  { path: "licenses/net10-hostpack/THIRD-PARTY-NOTICES.TXT", bytes: 83209,
    sha256: "30223b42688d7bd349b4dcf0008ee14b4f2364a6a7fc504ee2e4276f873c7e20" },
] as const;

export function readInventory() {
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
  for (const notice of NET10_NOTICES) {
    const file = actual.get(notice.path);
    if (file?.bytes !== notice.bytes || file.sha256.toLowerCase() !== notice.sha256) {
      throw new Error(`NET10 notice missing or changed in payload: ${notice.path}`);
    }
    // Only full evidence binds source inputs. Portable preflight checks content only.
    if (inputs) {
      const source = inputs.find(item => item.path === `native-prototype/${notice.path}`);
      if (source?.bytes !== notice.bytes || source.sha256.toLowerCase() !== notice.sha256) {
        throw new Error(`NET10 notice missing or changed in source inputs: ${notice.path}`);
      }
    }
  }
  if (inputs) {
    for (const expectedInput of NET10_BUILD_INPUTS) {
      const source = inputs.find(item => item.path === expectedInput.path);
      if (source?.bytes !== expectedInput.bytes || source.sha256.toLowerCase() !== expectedInput.sha256) {
        throw new Error(`NET10 bridge build input missing or changed: ${expectedInput.path}`);
      }
    }
    if (!inputs.some(item => item.path === "native-prototype/licenses/net10-hostpack/REVIEW.json")) {
      throw new Error("NET10 hostpack review missing in source inputs");
    }
    const manifest = inputs.find(file => file.path === "tools/lib/net10-bridge-data.json");
    if (manifest?.bytes !== manifestBytes || manifest.sha256.toLowerCase() !== manifestHash) {
      throw new Error("NET10 bridge reference missing or changed in source inputs");
    }
  }
}
