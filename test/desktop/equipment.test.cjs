const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');
const catalog = require('../../src/shared/catalog.json');

const panel = {
  overlayStates: {},
  document: { getElementById: () => ({}), querySelectorAll: () => [], createElement: () => ({}) },
  window: { ipc: { postMessage() {} }, matchMedia: () => ({ addEventListener() {} }) }
};
vm.runInNewContext(fs.readFileSync(path.join(__dirname, '../../src/desktop/web/panel.js'), 'utf8'), panel);

test('fixed slots do not borrow same-name equipment from another position', () => {
  const helm = {name:'同名'}, chest = {name:'同名'};
  const v = {source:{gear:{0:helm,1:chest,10:{name:'戒指'}}}};
  const rows = panel.gearRows(v);
  assert.equal(panel.planItem(rows.find(r=>r.slot==='头盔'),v), helm);
  assert.equal(panel.planItem(rows.find(r=>r.slot==='胸甲'),v), chest);
  assert.equal(panel.planItem({slot:'戒指一',name:'戒指'},v), null);
});

test('same-name weapons use valid source slots in import order, ambiguous caches stay unbound', () => {
  const a = {name:'同名',itemType:'Sword2H'}, b = {...a,itemType:'TwoHandedSword'};
  const rows = [a,b].map(x=>({slot:'双手剑',name:x.name}));
  const v = {gearAffixes:rows,source:{gear:{5:{...a,mods:{}},6:a,12:b,99:{...b}}}};
  assert.equal(panel.planItem(rows[0],v),a);
  assert.equal(panel.planItem(rows[1],v),b);
  assert.equal(panel.planItem(rows[0],{...v,gearAffixes:[rows[0]]}),null);
});

test('panel recognizes every imported weapon alias and ignores invalid sockets', () => {
  for(const [itemType,slot] of Object.entries(catalog.types)){
    const src = {name:'装备',itemType,sockets:{}};
    const row = {name:src.name,slot};
    const v = {gearAffixes:[row],source:{gear:{5:src}}};
    assert.equal(panel.planItem(row,v),src);
    assert.equal(panel.socketEntries(row,v,{}).length,0);
    assert.equal(panel.planItem({...row,slot:'头盔'},v),null);
  }
});

if (process.env.D4_IMPORT_EXPORT) {
  test('each exported equipment slot supplies exactly one panel row', () => {
    const dir = process.env.D4_IMPORT_EXPORT;
    const sessions = fs.readdirSync(dir).filter(name=>name.endsWith('.json'));
    assert.ok(sessions.length);
    for(const file of sessions){
      const {build,variant} = JSON.parse(fs.readFileSync(path.join(dir,file),'utf8'));
      const v = build.variants[variant];
      const remaining = new Set(Object.values(v.source.gear));
      for(const row of panel.gearRows(v)){
        assert.ok(remaining.delete(panel.planItem(row,v)), file+' '+row.slot+' '+row.name);
      }
      assert.equal(remaining.size,0,file);
    }
  });
}
