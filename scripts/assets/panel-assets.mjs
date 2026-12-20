// Canonicalize the embedded pack without decoding or re-encoding any asset.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({ options: {
  check: { type: "boolean" }, write: { type: "boolean" }, from: { type: "string" },
} });
assert(!(values.check && values.write), "Choose --check or --write");
assert(!values.from || values.write, "--from requires --write");
const file = name => new URL("../../data/" + name, import.meta.url);
// Validate a freshly generated pair before replacing any production files.
const input = name => values.from ? join(values.from, name) : file(name);
const pack = readFileSync(input("panel.pack"));
const index = JSON.parse(readFileSync(input("panel-index.json")));
// Client refreshes must keep independently authored portraits byte-for-byte.
if (values.from) {
  const previous = JSON.parse(readFileSync(file("panel-index.json")));
  const original = readFileSync(file("panel.pack"));
  for (const [key, [offset, size, source]] of Object.entries(previous)) {
    if (!source.startsWith("generated/portrait/")) continue;
    const [start, length, origin] = index[key] ?? [];
    assert.equal(origin, source, "Changed portrait origin: " + key);
    assert(original.subarray(offset, offset + size).equals(pack.subarray(start, start + length)),
      "Changed portrait bytes: " + key);
  }
}
let meta = readFileSync(file("panel-meta.json"));
const metadata = JSON.parse(meta);
if (values.from && existsSync(input("temper-groups.json"))) {
  metadata.temperGroups = JSON.parse(readFileSync(input("temper-groups.json")));
  meta = Buffer.from(JSON.stringify(metadata, null, 1) + "\n");
}
const sha = data => createHash("sha256").update(data).digest("hex");
const versions = new Set();
const ranges = new Map();
const blobs = new Map();
const rows = [];
let size = 0;
for (const key of Object.keys(index).sort()) {
  const [start, length, source] = index[key];
  assert(/^[\w-]+$/.test(key) && index[key].length === 3, key);
  assert(Number.isSafeInteger(start) && start >= 0 &&
    Number.isSafeInteger(length) && length >= 12 && start + length <= pack.length, key);
  if (key.startsWith('portrait-') && source === 'generated/portrait/'+key.slice(9)) {
    // Generated illustrations are independent of the client build.
  } else {
    assert(/^client\/[\w-]+\/.+/.test(source), key);
    versions.add(source.split("/")[1]);
  }
  if (ranges.has(start)) assert.equal(ranges.get(start), length, key);
  ranges.set(start, length);
  const bytes = pack.subarray(start, start + length);
  const tag = bytes.toString("latin1", 0, 4);
  assert(key.startsWith("font-")
    ? tag === "wOF2" && bytes.readUInt32BE(8) === length
    : (tag === "RIFF" && bytes.toString("latin1", 8, 12) === "WEBP" &&
       bytes.readUInt32LE(4) + 8 === length) || tag === "\x89PNG", key);
  const hash = sha(bytes);
  if (!blobs.has(hash)) {
    blobs.set(hash, { offset: size, bytes });
    size += length;
  }
  const blob = blobs.get(hash);
  assert(blob.bytes.equals(bytes), key);
  rows.push("  " + JSON.stringify(key) + ": " + JSON.stringify([blob.offset, length, source]));
}
assert.equal(versions.size, 1, "Expected one client build");
let end = 0;
for (const [start, length] of [...ranges].sort(([a], [b]) => a - b)) {
  assert.equal(start, end, "Gap or partial overlap in panel.pack");
  end += length;
}
assert.equal(end, pack.length);
const output = Buffer.concat([...blobs.values()].map(blob => blob.bytes));
const catalog = Buffer.from("{\n" + rows.join(",\n") + "\n}\n");
const summary = {
  client: [...versions][0], entries: rows.length, unique: blobs.size, bytes: size,
  sha256: { pack: sha(output), index: sha(catalog), metadata: sha(meta) },
};
const manifest = Buffer.from(JSON.stringify(summary, null, 2) + "\n");
for (const [name, bytes] of [["panel.pack", output], ["panel-index.json", catalog],
                            ["panel-meta.json", meta], ["panel-assets.json", manifest]]) {
  if (values.write) writeFileSync(file(name), bytes);
  else assert(readFileSync(file(name)).equals(bytes), name + " is out of sync");
}
console.log(summary);
