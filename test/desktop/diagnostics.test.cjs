const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const source = file => fs.readFileSync(path.join(__dirname, '../../src/desktop/web', file), 'utf8');

test('diagnostics settings expose the four limits and send independent changes to Rust', () => {
  const html = source('panel.html');
  const select = html.match(/<select id="diagnostics-max-mb" disabled>([\s\S]+?)<\/select>/)[1];
  assert.deepEqual([...select.matchAll(/<option value="(\d+)"[^>]*>(\d+) MB<\/option>/g)]
    .map(([, value, label]) => [value, label]), [['1', '1'], ['2', '2'], ['5', '5'], ['10', '10']]);
  assert.match(select, /<option value="2" selected>/);
  assert.match(html, /记录诊断日志（含运行日志与性能）/);

  const elements = new Map();
  const messages = [];
  const element = id => {
    if (!elements.has(id)) elements.set(id, { disabled: true });
    return elements.get(id);
  };
  const context = {
    overlayStates: {},
    document: { getElementById: element, querySelectorAll: () => [], createElement: () => ({}) },
    window: { ipc: { postMessage: message => messages.push(JSON.parse(message)) },
      matchMedia: () => ({ addEventListener() {} }) },
  };
  vm.runInNewContext(source('panel.js'), context);
  assert.deepEqual(messages.shift(), { ready: true });
  const check = element('diagnostics-enabled');
  const limit = element('diagnostics-max-mb');
  const logPath = 'C:\\HongHUD\\diagnostics.jsonl';
  const reply = (enabled, maxMb, error) => context.diagnosticsSettings({ enabled, maxMb, path: logPath, error });
  reply(false, 2);
  assert.equal(check.checked, false);
  assert.equal(limit.value, '2');
  assert.equal(element('diagnostics-log-path').textContent, logPath);
  const mini = element('hellwyrm-minimap'), world = element('hellwyrm-world');
  assert.match(html, /id="hellwyrm-minimap"/);
  assert.match(html, /id="hellwyrm-world"/);
  assert.equal(element('hellwyrm-options').disabled, true);
  assert.equal(element('hellwyrm-unavailable').hidden, false);
  context.diagnosticsSettings({enabled:false, maxMb:2, path:logPath, hellwyrmAvailable:true});
  assert.equal(element('hellwyrm-options').disabled, false);
  assert.equal(element('hellwyrm-unavailable').hidden, true);
  assert.equal(mini.checked && world.checked, true);
  mini.checked = false;
  mini.onchange();
  assert.deepEqual(messages.shift(), {hellwyrm_minimap:false});
  assert.equal(mini.disabled && world.disabled && check.disabled, true);
  context.diagnosticsSettings({enabled:false, maxMb:2, path:logPath, hellwyrmAvailable:true, hellwyrmMinimap:false, hellwyrmWorld:true});
  assert.equal(mini.checked || world.disabled, false);
  assert.equal(world.checked, true);
  world.checked = false;
  world.onchange();
  assert.deepEqual(messages.shift(), {hellwyrm_world:false});
  context.diagnosticsSettings({enabled:false, maxMb:2, path:logPath, hellwyrmAvailable:true, hellwyrmMinimap:false, hellwyrmWorld:true, error:'保存失败'});
  assert.equal(world.checked, true);
  assert.equal(element('settings-feedback').textContent, '保存失败');
  reply(false, 2);

  const details = element('always-show-details');
  assert.equal(details.checked, true);
  assert.match(element('context-hint').textContent, /自动展开/);
  context.diagnosticsSettings({enabled:false, maxMb:2, path:logPath, alwaysShowDetails:false});
  assert.equal(details.checked, false);
  details.checked = true;
  details.onchange();
  assert.deepEqual(messages.shift(), { always_show_affix_details: true });
  assert.equal(details.disabled, true);
  context.diagnosticsSettings({enabled:false, maxMb:2, path:logPath, alwaysShowDetails:true});
  assert.equal(details.disabled, false);
  assert.match(element('context-hint').textContent, /自动展开/);
  details.checked = false;
  details.onchange();
  assert.deepEqual(messages.shift(), { always_show_affix_details: false });
  context.diagnosticsSettings({enabled:false, maxMb:2, path:logPath, alwaysShowDetails:false});
  assert.match(element('context-hint').textContent, /F8/);

  limit.value = '5';
  limit.onchange();
  assert.deepEqual(messages.shift(), { diagnostics_max_mb: 5 });
  assert.equal(check.disabled && limit.disabled, true);
  reply(false, 5);
  assert.equal(limit.value, '5');
  assert.equal(check.disabled || limit.disabled, false);

  check.checked = true;
  check.onchange();
  assert.deepEqual(messages.shift(), { perf_telemetry: true });
  reply(false, 5, '无法保存诊断日志设置');
  assert.equal(check.checked, false);
  assert.equal(element('settings-feedback').hidden, false);
  assert.equal(element('settings-feedback').textContent, '无法保存诊断日志设置');
  reply(true, 5);
  assert.equal(check.checked, true);
  assert.equal(element('settings-feedback').hidden, true);
});
