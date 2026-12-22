const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const {icons} = require('../../src/shared/catalog.json');

const assets = path.resolve(__dirname, '../../data/assets');
const hubs = ['basic', 'core', 'defensive', 'brawling', 'weapon_mastery', 'ultimate'];

test('every class has six locally bundled skill category frames', () => {
  const ids = new Set();
  for (const [name, frames] of Object.entries(icons)) {
    assert.equal(frames.length, hubs.length, name);
    for (const id of frames) {
      assert.ok(Number.isInteger(id) && id > 0 && id <= 0xffffffff, name);
      ids.add(id + '.webp');
    }
  }
  for (const file of ids) {
    const bytes = fs.readFileSync(path.join(assets, file));
    assert.equal(bytes.toString('ascii', 0, 4), 'RIFF', file);
    assert.equal(bytes.readUInt32LE(4), bytes.length - 8, file);
    assert.equal(bytes.toString('ascii', 8, 16), 'WEBPVP8L', file);
  }
  for (const [index, hub] of hubs.entries()) {
    assert.deepEqual(fs.readFileSync(path.join(assets, 'hub_' + hub + '.webp')),
      fs.readFileSync(path.join(assets, icons.Barbarian[index] + '.webp')), hub);
  }
});
