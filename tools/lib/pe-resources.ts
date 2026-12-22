import { createHash } from "node:crypto";

const EXPECTED_ICON = "e75250148d3f6dec31d16b238ac236d632321dad7d42e3d857ab6df845f3aa65";
const EXPECTED_MANIFEST = "43037548c5cb1d7603eba6067ac6869d34cd543d312f3e8ace21c09cd451ed16";
const EXPECTED_VERSION_RESOURCE = "da8993e0480de7e0506258e3d35e051dc4c49495bfb40ba5453e148e2520121f";
const VERSION = [1, 5, 10, 0] as const;

function check(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Error(message);
}

function hash(bytes: Buffer): string {
  return createHash("sha256").update(bytes).digest("hex");
}

export interface EmbeddedResource {
  type: number;
  id: number;
  language: number;
  bytes: number;
  sha256: string;
}

/** Verify this constrained PE build output without launching it. */
export function inspectEmbeddedResources(image: Buffer, ico: Buffer, manifestTemplate: Buffer) {
  check(hash(ico) === EXPECTED_ICON, "unexpected source icon");
  const iconCount = ico.readUInt16LE(4);
  check(hash(manifestTemplate) === EXPECTED_MANIFEST, "unexpected source manifest");
  const renderedManifest = Buffer.from(manifestTemplate.toString("utf8").replace("@VERSION@", "1.5.10.0"));
  check(renderedManifest.includes(Buffer.from('level="requireAdministrator" uiAccess="false"'))
    && renderedManifest.includes(Buffer.from(">PerMonitorV2<")), "source manifest policy");
  check(image.length >= 256, "truncated PE image");

  const u16 = (p: number) => image.readUInt16LE(p);
  const u32 = (p: number) => image.readUInt32LE(p);
  const pe = u32(60);
  check(pe >= 64 && pe + 24 <= image.length, "truncated PE headers");
  const opt = pe + 24, sectionsCount = u16(pe + 6), optSize = u16(pe + 20);
  check(u16(0) === 0x5a4d && u32(pe) === 0x4550 && u16(pe + 4) === 0x8664
    && sectionsCount > 0 && sectionsCount <= 96, "expected AMD64 PE");
  check(opt + optSize + sectionsCount * 40 <= image.length && optSize >= 136
    && u16(opt) === 0x20b && u16(opt + 68) === 2 && u32(opt + 108) >= 3,
  "expected PE32+ GUI and resource directory");
  const rva = u32(opt + 128), span = u32(opt + 132);
  const sections = Array.from({ length: sectionsCount }, (_, i) => opt + optSize + 40 * i).filter((h) => {
    const delta = rva - u32(h + 12);
    return delta >= 0 && delta + span <= Math.min(u32(h + 8), u32(h + 16));
  });
  check(sections.length === 1 && span >= 16, "resource section mapping");
  const section = sections[0]!;
  const base = u32(section + 20) + rva - u32(section + 12);
  check(image.toString("ascii", section, section + 5) === ".rsrc"
    && base + span <= image.length, "resource section bounds");
  const at = (relative: number, bytes: number) => {
    check(Number.isSafeInteger(relative) && Number.isSafeInteger(bytes) && relative >= 0
      && bytes > 0 && relative + bytes <= span, "resource directory bounds");
    return base + relative;
  };
  const entries: EmbeddedResource[] = [];
  const leaves = new Map<string, { offset: number; bytes: number }>();
  function walk(relative: number, path: number[]) {
    const directory = at(relative, 16), count = u16(directory + 14);
    check(u16(directory + 12) === 0 && count > 0 && count <= 16, "resource directory count");
    let previous = -1;
    for (let i = 0; i < count; i++) {
      const entry = at(relative + 16 + i * 8, 8), id = u32(entry), next = u32(entry + 4);
      check(id <= 65535 && id > previous, "resource identifier order");
      previous = id;
      if (path.length < 2) {
        check(next >= 0x80000000, "expected resource directory");
        walk(next - 0x80000000, [...path, id]);
      } else {
        check(next < 0x80000000, "expected resource data leaf");
        const dataEntry = at(next, 16), bytes = u32(dataEntry + 4);
        const offset = at(u32(dataEntry) - rva, bytes);
        check(u32(dataEntry + 12) === 0, "resource reserved field");
        const key = `${path[0]!}/${path[1]!}`;
        check(!leaves.has(key), "duplicate resource leaf");
        leaves.set(key, { offset, bytes });
        entries.push({ type: path[0]!, id: path[1]!, language: id, bytes,
          sha256: hash(image.subarray(offset, offset + bytes)) });
      }
    }
  }
  walk(0, []);
  check(entries.length === 3 + iconCount && new Set(entries.map((item) => item.language)).size === 1
    && entries[0]!.language === 1033, "expected manifest, version, icon group and icon frames in one English locale");
  const expectedSet = Array.from({ length: iconCount }, (_, i) => i + 1).map((id) => `3/${id}`)
    .concat(["14/1", "16/1", "24/1"]).sort();
  check(entries.map(({ type, id }) => `${type}/${id}`).sort().join(",") === expectedSet.join(","),
    "unexpected resource identifiers");
  const get = (type: number, id: number) => {
    const leaf = leaves.get(`${type}/${id}`);
    check(leaf, `missing resource ${type}/${id}`);
    return image.subarray(leaf.offset, leaf.offset + leaf.bytes);
  };
  const manifest = get(24, 1);
  check(manifest.equals(renderedManifest), "embedded manifest differs from policy template");

  const version = get(16, 1), fixed = 40;
  check(version.length >= 92 && version.length === 656 && hash(version) === EXPECTED_VERSION_RESOURCE
    && version.readUInt16LE(0) === version.length && version.readUInt16LE(2) === 52
    && version.toString("utf16le", 6, 38) === "VS_VERSION_INFO\0"
    && version.readUInt32LE(fixed) === 0xfeef04bd, "invalid VS_VERSION_INFO structure");
  for (const start of [fixed + 8, fixed + 16]) {
    check(version.readUInt32LE(start) === (VERSION[0] << 16 | VERSION[1])
      && version.readUInt32LE(start + 4) === (VERSION[2] << 16 | VERSION[3]), "embedded file/product version");
  }

  const group = get(14, 1);
  check(iconCount === 9 && group.length === 6 + 14 * iconCount
    && group.subarray(0, 6).equals(ico.subarray(0, 6)), "icon group header");
  const ids = new Set<number>();
  const frames: Array<{ id: number; width: number; height: number; bytes: number; sha256: string }> = [];
  let cursor = 6 + 16 * iconCount;
  for (let i = 0; i < iconCount; i++) {
    const source = 6 + 16 * i, row = 6 + 14 * i, id = group.readUInt16LE(row + 12);
    check(group.subarray(row, row + 12).equals(ico.subarray(source, source + 12))
      && id > 0 && !ids.has(id), `icon group frame ${i}`);
    ids.add(id);
    const data = get(3, id), bytes = group.readUInt32LE(row + 8);
    check(bytes === data.length && ico.readUInt32LE(source + 12) === cursor
      && data.equals(ico.subarray(cursor, cursor + bytes)), `icon frame data ${i}`);
    frames.push({ id, width: group[row] || 256, height: group[row + 1] || 256, bytes,
      sha256: hash(data) });
    cursor += bytes;
  }
  check(cursor === ico.length, "icon bytes not completely represented");
  return { format: "AMD64 PE32+ GUI", resources: entries, frames,
    manifestSha256: hash(manifest), version: VERSION.join("."),
    scope: "Embedded resource integrity only; no application execution or acceptance." };
}
