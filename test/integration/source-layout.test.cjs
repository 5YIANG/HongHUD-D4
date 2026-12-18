const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

function layout(root) {
  const script = path.resolve(__dirname, '../../scripts/build/Get-SourceLayout.ps1');
  const result = execFileSync('powershell.exe', [
    '-NoProfile', '-ExecutionPolicy', 'RemoteSigned', '-Command',
    '$ErrorActionPreference = "Stop"; & $env:LAYOUT_SCRIPT -Root $env:LAYOUT_ROOT | ConvertTo-Json -Compress'
  ], {
    env: {...process.env, LAYOUT_SCRIPT: script, LAYOUT_ROOT: root},
    windowsHide: true, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']
  });
  return JSON.parse(result);
}

test('launcher resolves both binaries and catalog from one worktree', {skip: process.platform !== 'win32'}, t => {
  assert.deepEqual(layout(path.resolve(__dirname, '../..')), {
    Desktop: 'src/desktop', Overlay: 'src/overlay', Catalog: 'src/shared/catalog.json'
  });
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'HongHUD old layout '));
  t.after(() => fs.rmSync(root, {recursive: true, force: true}));
  function add(file) {
    const target = path.join(root, file);
    fs.mkdirSync(path.dirname(target), {recursive: true});
    fs.writeFileSync(target, '');
  }
  add('desktop_native/Cargo.toml');
  add('overlay_native/Cargo.toml');
  add('desktop_native/src/catalog.json');
  assert.deepEqual(layout(root), {
    Desktop: 'desktop_native', Overlay: 'overlay_native', Catalog: 'desktop_native/src/catalog.json'
  });
  add('shared/catalog.json');
  assert.equal(layout(root).Catalog, 'shared/catalog.json');
  add('src/desktop/Cargo.toml');
  assert.throws(() => layout(root), /src\/overlay\/Cargo.toml/);
});

test('refresh retires removed development assets without touching unrelated files', {skip: process.platform !== 'win32'}, t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'HongHUD assets '));
  t.after(() => fs.rmSync(root, {recursive: true, force: true}));
  const dev = path.join(root, 'dist/dev');
  const assets = path.join(dev, 'run/data/assets');
  const source = path.join(root, 'data/assets');
  const keep = ['hub_basic.webp', 'ocr/tiny_det.onnx'];
  const stale = ['hub_old.webp', '456.webp', 'ocr/old.onnx'];
  for (const folder of [assets,source]) {
    fs.mkdirSync(path.join(folder,'ocr'), {recursive:true});
    for (const name of keep) fs.writeFileSync(path.join(folder,name),name);
  }
  for (const name of [...stale,'123.webp','local.txt']) fs.writeFileSync(path.join(assets,name),name);
  const script = path.resolve(__dirname, '../../scripts/build/Move-StaleDevAssets.ps1');
  for (let i=0;i<2;i++) {
    execFileSync('powershell.exe', ['-NoProfile','-ExecutionPolicy','RemoteSigned','-File',
      script,'-Root',root,'-IconIds','123'], {windowsHide:true});
  }
  const retired = fs.readdirSync(dev).filter(p=>p.startsWith('retired-assets-'));
  assert.equal(retired.length,1);
  for (const name of stale) {
    assert.equal(fs.existsSync(path.join(assets,name)),false);
    assert.equal(fs.readFileSync(path.join(dev,retired[0],name),'utf8'),name);
  }
  for (const name of [...keep,'123.webp','local.txt']) {
    assert.equal(fs.readFileSync(path.join(assets,name),'utf8'),name);
  }
});
