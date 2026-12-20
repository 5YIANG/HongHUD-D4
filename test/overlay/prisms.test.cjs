'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const table = require('../../data/prisms.json');
const original = require('../fixtures/prisms-pr30.json');

test('74542 shaping recipes preserve every PR #30 pool and its client references', () => {
  assert.equal(table.build, '3.3.1.74542');
  const items = new Map(table.items.map(p => [p.snoItem, p.name.replace(/调谐棱柱$/, '')]));
  assert.equal(items.size, 6);
  for (const field of ['frame', 'snoRecipe', 'key']) {
    assert.equal(new Set(table.items.map(p => p[field])).size, 6);
  }
  for (const p of table.items) {
    assert.equal(p.snoTexture, 2576685);
    assert.ok(fs.existsSync(path.join(__dirname, '../../data/prism_icons', p.snoItem + '.webp')));
  }
  const rows = new Map(table.entries.map(row => [row.label, row]));
  assert.equal(rows.size, 287);
  assert.equal(table.entries.length, rows.size);
  const seen = new Set();
  let multi = 0;
  for (const [raw, expected] of original.entries) {
    const label = raw.replace(/[^\u4e00-\u9fff]/g, '');
    const row = rows.get(label);
    assert.ok(row, raw);
    rows.delete(label);
    assert.deepEqual(row.snoItem.map(id => items.get(id)), expected, raw);
    if (row.snoItem.length > 1) multi++;
    assert.ok(row.snoAffix.length > 0);
    for (const id of row.snoAffix) {
      assert.ok(Number.isInteger(id) && id > 0 && !seen.has(id), raw);
      seen.add(id);
    }
  }
  assert.equal(rows.size, 0);
  assert.equal(seen.size, 331);
  assert.equal(multi, 13);
});
