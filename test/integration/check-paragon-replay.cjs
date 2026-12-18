// Run the original three replay checks with an explicit campaign and image set.
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const root = join(__dirname, '../..');
const folder = join(root, 'test/fixtures/paragon');
const selection = join(folder, '25bm-v5.json');
const session = JSON.parse(readFileSync(selection, 'utf8'));
const build = session.build;
const variant = build.variants[session.variant];
assert.equal(build.bd, '25BM');
assert.equal(build.source.revision, '1797043679434');
assert.equal(variant.source.number, 5);
assert(build.paragonCatalogComplete && variant.paragonTopologyComplete);
const [parent, child] = variant.paragon;
assert.deepEqual([parent.id, child.id], ['Paragon_Barb_00', 'Paragon_Barb_02']);
assert.deepEqual([parent.selected.length, child.selected.length], [32, 65]);
assert.deepEqual(child.connection, {parent: parent.id, direction: [0, -1]});
assert.deepEqual([parent.rotation, child.rotation], [0, 0]);

const result = spawnSync('cargo', [
    'test', '--release', '--offline', '--locked', '--manifest-path', 'src/overlay/Cargo.toml',
    '--bin', 'HongHUD-Overlay', 'paragon::guide::preview_replay::',
    '--', '--ignored', '--nocapture', '--test-threads=1',
], {
    cwd: root, encoding: 'utf8', windowsHide: true,
    env: {
        ...process.env,
        D4_PARAGON_SELECTION: selection,
        D4_PARAGON_BOARD: join(folder, 'root.jpg'),
        D4_PARAGON_PREVIEW: join(folder, 'blood-rage.jpg'),
        D4_PARAGON_PANNED: join(folder, 'blood-rage-pan.jpg'),
    },
});
if (result.error) throw result.error;
process.stdout.write(result.stdout);
process.stderr.write(result.stderr);
assert.equal(result.status, 0);
assert.match(result.stdout, /test result: ok\. 3 passed; 0 failed/);
assert.match(result.stdout, /D4_PARAGON_BOARD: marks=32\b/);
assert.match(result.stdout, /D4_PARAGON_PREVIEW: marks=65\b/);
