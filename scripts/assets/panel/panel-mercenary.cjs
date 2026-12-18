// Generate plain text locally, never evaluate imported guide text as code.
const fs = require('node:fs');
const path = require('node:path');
const {values} = require('node:util').parseArgs({options: {
  library: {type:'string'}, write: {type:'boolean'}
}});
if (!values.library) throw Error('Expected --library <current> [--write]');
const root = path.resolve(__dirname, '../../..');
const read = name => fs.readFileSync(path.resolve(root, name), 'utf8');
const report = JSON.parse(fs.readFileSync(path.resolve(values.library, "report.json"), "utf8"));
if (report.build !== "74542_Win64Client_3_3_1") throw Error("Unexpected client export version");
const client = {formula:JSON.parse(read(path.resolve(values.library, 'formula.json')))};
const code = read('experiments/build-planner/formula.js').split('function rollValue(')[0];
const engine = new Function('client',code+'\nconst bastionKey="Spiritborn_Talent_Forest_4";return {interpreter,calcMissing}')(client);
const catalog = JSON.parse(read('test/baselines/mercenary-11.json')).catalog;
const {members} = catalog;
const meta = JSON.parse(read('data/panel-meta.json'));
meta.mercenaryCatalog = catalog;
meta.merc = {};
delete meta.unique.S15_Charm_Unique_Annihilus;
for (const {nodes} of members) for (const {skill} of nodes) {
  const raw = client.formula.powers[skill.key]?.text.desc;
  if (!raw) continue;
  // No player weapon is equipped in the static catalog. Use the game's qualitative branch.
  const cfg = {attrs:{},weapon:0,cdr:0,equipped:new Map()};
  const desc = engine.interpreter(cfg,skill.key,1).text(raw).replaceAll('<br>','\n').replace(/<[^>]*>/g,'');
  const valid = desc.split('\n').filter(line=>!/(待定|NaN|undefined|Infinity)/.test(line)).join('\n');
  if(valid.trim()) meta.merc[skill.key] = {id:skill.id,desc:valid};
}
console.log(Object.keys(meta.merc).length, [...engine.calcMissing].slice(0,5));
if (values.write) fs.writeFileSync(path.join(root,'data/panel-meta.json'),JSON.stringify(meta,null,1)+'\n');
