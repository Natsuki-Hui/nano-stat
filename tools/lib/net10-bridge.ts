import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { FileIdentity } from "../evidence.ts";

// Raw candidate-payload.json from the isolated win-x64 .NET 10.0.16 publish.
// Never take the reference inventory or its digest from the candidate under test.
const manifestHash = "1922efec7455c064978acc76feeed1f7c5d3d8304d7e3a9106f1622843976e45";
type Payload = FileIdentity & { role: string };

// Only files different from R20. The first R92 replay already matched its EXE.
// See docs/BRIDGE-NET10-CANDIDATE.md for the complete tree identities.
export const REVIEW_ONLY_NET10 = {
  R88: {
    "lhm-bridge.dll": "198d838b8081794dbb09561175fc3aeb114c4511c4b71aca1db98e69666b6ca8",
    "lhm-bridge.exe": "e386ec38c7fcf34f91437c34c76d901a52aef85f3afa9c3d9ccb75aee36ff58c",
    "lhm-bridge.pdb": "4890db1729197cfd4f85433263e34518423a223564e03580de8374ed51ee2064",
  },
  R89: {
    "lhm-bridge.dll": "827fbf62b5cfd02e6cb788a81d6945df3c88edd4a105b5c6d867235fbb714074",
    "lhm-bridge.exe": "6c15a5b27c20feb2f2dd77a01f3c12281b82164bc8a0805760b493360964c9e1",
    "lhm-bridge.pdb": "5bc28f920279c8b7156ba941a285a9370474721ab993fc911beee21054987f43",
  },
  R90: {
    "lhm-bridge.dll": "67321c9f9f033a126ea1f8710e2670b0db80e786baa9aef3307618a77d320606",
    "lhm-bridge.exe": "846290f07eaec2e73c9cb1178b5e38a94ddf5ec331f16bbf4abbe9ef1ded5f9b",
    "lhm-bridge.pdb": "98499b4c7cbb9572bac70c2a5d608214e932cbb32cd4433a7a8f62b9b9f00742",
  },
  R92Partial: {
    "lhm-bridge.dll": "81d11073e163501996b364174dfade97520cc133534fde62ee8d45e8b5db446f",
    "lhm-bridge.pdb": "a3e97ce4c6093fc3834cd6c6846ffce3c4349c3f9141c4e11a9e6217bc51a471",
  },
} as const;
const reviewOnly = new Set<string>(Object.values(REVIEW_ONLY_NET10).flatMap(row => Object.values(row)));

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

// Repository review evidence only, not payload requirements or license choices.
export const NET10_REVIEW_INPUTS = [
  { path: "native-prototype/licenses/net10-hostpack/REVIEW.json", bytes: 2231,
    sha256: "728bd10342140dc43cfcfa4489dd1301199614acd8016e53636eb24329ff9c58" },
  { path: "native-prototype/licenses/net10-hostpack/Microsoft.NETCore.App.Host.win-x64.nuspec", bytes: 1019,
    sha256: "434eb7dd07e38c842fefc5b8c82185a91b1a20e4dc4487d87aa1e1646df1f67f" },
  { path: "native-prototype/licenses/net10-dependencies/REVIEW.json", bytes: 33412,
    sha256: "73bc62666ed4003d345bf861333c5b68f4727442f378026632f7df7380415aa3" },
  { path: "native-prototype/licenses/net10-dependencies/MS-RESOURCES.json", bytes: 5521,
    sha256: "819dfc71075bb4d70d741c0d2cc759f8a9de16ed6f88f1dbe014e38791ba2f4f" },
  { path: "native-prototype/licenses/net10-dependencies/MONO-REVIEW.json", bytes: 9130,
    sha256: "e2d1885579bc70e39ec8925be61afe5b790d4eefbc792456af2c84dae29aff78" },
  { path: "native-prototype/licenses/net10-dependencies/MONO-GNU-REVIEW.json", bytes: 15705,
    sha256: "f0471f4704e4ef402603e7b052f2dfa29b9fe1dad8ba29a6d2d6584d178acdc7" },
  { path: "native-prototype/licenses/net10-dependencies/originals/BlackSharp-MPL.txt", bytes: 16757,
    sha256: "c6c0fb1ab8557f8a068689cdb4522bfd09e01b6cc853f5aa9aa3f7c141c2f67c" },
  { path: "native-prototype/licenses/net10-dependencies/originals/DiskInfoToolkit-NOTICES.txt", bytes: 1142,
    sha256: "88bfe8bcf6132ccd09e4a99e96df3d981346e9161def35577c28aa9aa4bbb1f9" },
  { path: "native-prototype/licenses/net10-dependencies/originals/DiskInfoToolkit-RAMSPDToolkit-MPL.txt", bytes: 16726,
    sha256: "3f3d9e0024b1921b067d6f7f88deb4a60cbe7a78e76c64e3f1d7fc3b779b9d04" },
  { path: "native-prototype/licenses/net10-dependencies/originals/Info-ZIP-UnZip-5.50-LICENSE.txt", bytes: 3020,
    sha256: "4d8fc3e48f9a5ee30144d6ec2465c238a3d54688183c41941a109d9c24dde9b9" },
  { path: "native-prototype/licenses/net10-dependencies/originals/LibreHardwareMonitor-MPL.txt", bytes: 16725,
    sha256: "1f256ecad192880510e84ad60474eab7589218784b9a50bc7ceee34c2b91f1d5" },
  { path: "native-prototype/licenses/net10-dependencies/originals/LibreHardwareMonitor-NOTICES.txt", bytes: 25905,
    sha256: "a60d5ee62f4d700caff38566f42874d554b8b530437c72804fb28b958cfbda9b" },
  { path: "native-prototype/licenses/net10-dependencies/originals/Mono-PATENTS-at-5.8.0.127.txt", bytes: 2303,
    sha256: "4d764e3d098f8aad23f70f29e34165c7836b7e1cc49ced2a73b175edb89e4891" },
  { path: "native-prototype/licenses/net10-dependencies/originals/Mono-Repository-LICENSE-at-5.8.0.127.txt", bytes: 73480,
    sha256: "b9c18de6ef820b23a9e9db3bddc3820fb42a10bfd90006cd48235f9943827f71" },
  { path: "native-prototype/licenses/net10-dependencies/originals/dotnet-MIT.txt", bytes: 1115,
    sha256: "ae48df11a335dc1a615f4f938b69cba73bcf4485c4f97af49b38efb0f216353b" },
  { path: "native-prototype/licenses/net10-dependencies/originals/dotnet-NOTICES.txt", bytes: 265585,
    sha256: "4bef6a7e7b359869d751c9ff70274a80a0f626927afa5a0681583c1b1861267b" },
  { path: "native-prototype/licenses/net10-dependencies/originals/runtime-MIT.txt", bytes: 1116,
    sha256: "cfc21f5e8bd655ae997eec916138b707b1d290b83272c02a95c9f821b8c87310" },
  { path: "native-prototype/licenses/net10-dependencies/originals/runtime-NOTICES.txt", bytes: 76623,
    sha256: "66f1d4e44973185519bb4aa8a9718eb22fc7af2cc532e3ae9cfc4c127ee7fc54" },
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
  { path: "licenses/net10-dependencies/originals/BlackSharp-MPL.txt", bytes: 16757,
    sha256: "c6c0fb1ab8557f8a068689cdb4522bfd09e01b6cc853f5aa9aa3f7c141c2f67c" },
  { path: "licenses/net10-dependencies/originals/DiskInfoToolkit-NOTICES.txt", bytes: 1142,
    sha256: "88bfe8bcf6132ccd09e4a99e96df3d981346e9161def35577c28aa9aa4bbb1f9" },
  { path: "licenses/net10-dependencies/originals/DiskInfoToolkit-RAMSPDToolkit-MPL.txt", bytes: 16726,
    sha256: "3f3d9e0024b1921b067d6f7f88deb4a60cbe7a78e76c64e3f1d7fc3b779b9d04" },
  { path: "licenses/net10-dependencies/originals/dotnet-MIT.txt", bytes: 1115,
    sha256: "ae48df11a335dc1a615f4f938b69cba73bcf4485c4f97af49b38efb0f216353b" },
  { path: "licenses/net10-dependencies/originals/dotnet-NOTICES.txt", bytes: 265585,
    sha256: "4bef6a7e7b359869d751c9ff70274a80a0f626927afa5a0681583c1b1861267b" },
  { path: "licenses/net10-dependencies/originals/Info-ZIP-UnZip-5.50-LICENSE.txt", bytes: 3020,
    sha256: "4d8fc3e48f9a5ee30144d6ec2465c238a3d54688183c41941a109d9c24dde9b9" },
  { path: "licenses/net10-dependencies/originals/LibreHardwareMonitor-MPL.txt", bytes: 16725,
    sha256: "1f256ecad192880510e84ad60474eab7589218784b9a50bc7ceee34c2b91f1d5" },
  { path: "licenses/net10-dependencies/originals/LibreHardwareMonitor-NOTICES.txt", bytes: 25905,
    sha256: "a60d5ee62f4d700caff38566f42874d554b8b530437c72804fb28b958cfbda9b" },
  { path: "licenses/net10-dependencies/originals/Mono-PATENTS-at-5.8.0.127.txt", bytes: 2303,
    sha256: "4d764e3d098f8aad23f70f29e34165c7836b7e1cc49ced2a73b175edb89e4891" },
  { path: "licenses/net10-dependencies/originals/Mono-Repository-LICENSE-at-5.8.0.127.txt", bytes: 73480,
    sha256: "b9c18de6ef820b23a9e9db3bddc3820fb42a10bfd90006cd48235f9943827f71" },
  { path: "licenses/net10-dependencies/originals/runtime-MIT.txt", bytes: 1116,
    sha256: "cfc21f5e8bd655ae997eec916138b707b1d290b83272c02a95c9f821b8c87310" },
  { path: "licenses/net10-dependencies/originals/runtime-NOTICES.txt", bytes: 76623,
    sha256: "66f1d4e44973185519bb4aa8a9718eb22fc7af2cc532e3ae9cfc4c127ee7fc54" },
  { path: "licenses/net10-dependencies/Database-BSD-3-Clause-NOTICE.txt", bytes: 2536,
    sha256: "665e51d014dc12432828a7cc73bb4c6c9fc825cbdbfd8f39d2b4901a35f9c3ae" },
  { path: "licenses/net10-dependencies/OWNER-REVIEW-DECISIONS.json", bytes: 14932,
    sha256: "26e5447fcd886dc53947a731898d52c2cad1b8f03ea40ccd7365543d73bae6ce" },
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
 * R20 outputs select this inventory. Review-only rebuilds are not candidates.
 * Common runtime/package DLLs alone cannot distinguish the old bridges. */
export function validateNet10BridgePayload(assembled: string, payload: readonly Payload[], inputs?: readonly FileIdentity[]): void {
  // Read inside the CLI error boundary and recheck on every verification.
  const { rows, markers, expected, bytes: manifestBytes } = readInventory();
  const review = payload.find(file => reviewOnly.has(file.sha256.toLowerCase()));
  if (review) throw new Error(`review-only NET10 bridge output: ${review.path}`);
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
    for (const [kind, required] of [["bridge build", NET10_BUILD_INPUTS], ["review", NET10_REVIEW_INPUTS]] as const) {
      for (const expectedInput of required) {
        const source = inputs.find(item => item.path === expectedInput.path);
        if (source?.bytes !== expectedInput.bytes || source.sha256.toLowerCase() !== expectedInput.sha256) {
          throw new Error(`NET10 ${kind} input missing or changed: ${expectedInput.path}`);
        }
      }
    }
    const manifest = inputs.find(file => file.path === "tools/lib/net10-bridge-data.json");
    if (manifest?.bytes !== manifestBytes || manifest.sha256.toLowerCase() !== manifestHash) {
      throw new Error("NET10 bridge reference missing or changed in source inputs");
    }
  }
}
