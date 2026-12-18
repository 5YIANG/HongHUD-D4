const { test } = require('node:test');
const assert = require('node:assert/strict');
const { verifyManifest, uniqueFolder, missing, verifyFiles, sync } = require('../../scripts/release/sync-quark.cjs');

test('a retry sends only missing items, and never overwrites conflicts', () => {
  const files = [{name: 'build.zip.sha256', size: 100}, {name: 'build.zip', size: 200}];
  const remote = files.map(({name, size}) => ({filename: name, size}));
  assert.deepEqual(missing([], files), files);
  assert.deepEqual(missing(remote.slice(0, 1), files), files.slice(1));
  assert.deepEqual(missing(remote, files), []);
  assert.throws(() => missing([...remote, ...remote], files), /Conflict/);
  assert.throws(() => missing([{...remote[0], size: 10}], files), /Conflict/);
});
test('reject ambiguous or missing directories', () => {
  const folder = {filename: '洪哥暗黑4助手-HongHUD', fid: '1', file_type: '0'};
  assert.equal(uniqueFolder([folder]), '1');
  assert.throws(() => uniqueFolder([]));
  assert.throws(() => uniqueFolder([folder, folder]));
});
test('non-stable and invalid tags never reach storage', () => {
  for (const tag of ['main', 'v1.2.3-beta', '../release', 'v1.2.3+4'])
    assert.throws(() => verifyFiles('.', tag), /stable/);
});
test('reject unsigned release data before using the version in a URL', () => {
  const payload = Buffer.from('{"version":"v1.2.3"}').toString('base64');
  assert.throws(() => verifyManifest(JSON.stringify({payload, signature: 'AAAA'})), /signature/);
});

test('--check reports missing files without uploading', async t => {
  const fs = require('node:fs');
  const path = require('node:path');
  const dir = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'quark-check-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const folder = {filename: '洪哥暗黑4助手-HongHUD', fid: '1', file_type: '0'};
  const calls = [];
  function run(command) {
    calls.push(command);
    if (command === 'share-detail') return {files: [folder]};
    assert.ok(['search', 'browse'].includes(command), 'unexpected command: ' + command);
    const file_path = path.join(dir, command);
    const entry = command === 'search' ? folder : {filename: 'old.zip', size: 1, created_at: 1};
    fs.writeFileSync(file_path, JSON.stringify(entry));
    return {file_path};
  }
  await sync(dir, 'v1.2.3', true, [{name: 'new.zip', size: 2}], run);
  assert.deepEqual(calls, ['share-detail', 'search', 'browse', 'browse']);
});
