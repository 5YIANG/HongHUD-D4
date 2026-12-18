'use strict';
// node test/desktop/check-panel-guides.cjs <D2Core capture directory> <D4_IMPORT_EXPORT>
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const trees = require('../../data/skilltree_zhCN.json');
const [, , captures, exported] = process.argv;
const read = (dir,file)=>JSON.parse(fs.readFileSync(path.join(dir,file),'utf8'));
const seen = new Set(), classes = new Set(), guides = new Map();
let boards=0, ranks=0, gear=0;
for(const file of fs.readdirSync(exported).filter(f=>f.endsWith('.json'))) {
  const {build:b,variant:i}=read(exported,file);
  assert.match(b.bd,/^[a-zA-Z0-9]+$/);
  const raw=read(captures,b.bd+'.json').variants;
  guides.set(b.bd,raw.length);
  classes.add(b.class);
  const v=b.variants[i], original=raw[i];
  assert(!seen.has(b.bd+'/'+i),file);
  seen.add(b.bd+'/'+i);
  for(const k of ['gear','skill','paragon','mercenary','warplan','charms','expertise','equipSkills'])
    assert.deepEqual(v.source[k],original[k],file+' '+k);
  const picked={};
  for(const n of v.nodes) {
    const r=trees[b.class].nodes.find(a=>a.id===n.id).reward;
    picked[r.mod==null?r.id:r.id+'_'+r.mod]=n.points;
    ranks+=n.points;
  }
  assert.deepEqual(picked,Object.fromEntries(Object.entries(original.skill||{}).filter(([,v])=>v>0)),file+' ranks');
  const active=Object.entries(original.paragon||{}).filter(([,x])=>x&&!x.deleted&&x.data?.length);
  assert.equal(active.length,v.paragon.length,file+' boards');
  for(const board of v.paragon) {
    const src=original.paragon[board.id];
    assert.equal(board.rotation,src.rotate||0,file);
    assert.deepEqual(board.selected,src.data.map(x=>x.split('_',2).map(Number)),file+' cells');
    boards++;
  }
  gear+=v.gearAffixes.length;
}
assert(seen.size>0);
assert.equal(seen.size,[...guides.values()].reduce((a,b)=>a+b,0));
console.log({classes:classes.size,guides:guides.size,variants:seen.size,boards,ranks,gear});
