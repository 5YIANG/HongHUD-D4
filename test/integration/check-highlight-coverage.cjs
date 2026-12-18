const assert = require('node:assert/strict');
const { readFileSync, existsSync } = require('node:fs');
const { join } = require('node:path');
const { builds, live, url } = require('./highlight-inventory.cjs');

const docs = join(__dirname,'../../docs');
const lines = readFileSync(join(docs,'highlight-coverage.md'),'utf8').split(/\r?\n/);
function table(heading, width) {
    const start = lines.findIndex(line=>line.startsWith('| '+heading+' |'));
    assert(start >= 0, heading);
    const rows = [];
    for (let i=start+2; lines[i]?.startsWith('|'); i++) {
        const cells = lines[i].split('|').slice(1,-1).map(c=>c.trim());
        assert(cells.length === width && cells.every(Boolean), lines[i]);
        rows.push(cells);
    }
    assert(rows.length, heading);
    return rows;
}
const fields = table('归一键',9), scenes = table('编号',6), rules = table('编号 · 验收',9);
const summary = table('口径',7), manifest = table('配装',5);
const statuses = ['已支持','部分支持','待开发','待取样','无可见对象'];
const unique = keys => assert.equal(new Set(keys).size, keys.length, 'duplicate row');
unique(fields.map(r=>r[0]));
unique(scenes.map(r=>r[0]+'@'+r[1]));
unique(rules.map(r=>r[0]));
const targets = new Set(rules.map(r=>r[0]));
assert.deepEqual(new Set(fields.map(r=>r[6])),targets);
assert.deepEqual(new Set(scenes.map(r=>r[0])),targets);
for (const [i,rows] of [fields,scenes].entries()) {
    const counts = statuses.map(s=>rows.filter(r=>r.at(-1)===s).length);
    assert.equal(counts.reduce((a,b)=>a+b),rows.length);
    assert.deepEqual(summary[i].slice(1).map(Number),[...counts,rows.length]);
    console.log(summary[i][0],rows.length,counts);
}
for (const row of scenes) {
    const local = row[4].match(/\]\((.+)\)/);
    if (local) assert(existsSync(join(docs,local[1])),row[4]);
}
const links = new Set();
assert.equal(manifest.length, builds.length);
for (const [i,row] of manifest.entries()) {
    const id = builds[i];
    assert(row[0].endsWith('('+url(id)+')'));
    links.add(row[0]);
    const names = row[4].split('、');
    for (const [index,entry] of names.entries()) {
        const link = '['+id+'/'+(index+1)+']('+url(id,index+1)+')';
        assert(entry.startsWith(link+' '), entry);
        links.add(link);
    }
}
for (const row of fields) assert(links.has(row[2]) && Number(row[4])>0, row[0]);
console.log('builds', builds.length, 'variants', links.size-builds.length, 'targets',targets.size);
if (process.argv.includes('--live')) {
    live().then(snapshot=>{
        const records = new Map(fields.map(r=>[r[0].slice(1,-1),Number(r[4])]));
        assert.deepEqual(new Set(snapshot.fields.keys()), new Set(records.keys()), 'field drift');
        for (const [i,m] of snapshot.manifest.entries()) {
            const row = manifest[i];
            assert.equal(m.class,row[1]);
            assert.equal(m.season+'/'+m.channel,row[2]);
            assert.equal(String(m.revision),row[3].slice(1,-1),m.id+' changed');
            assert.deepEqual(m.names.map(n=>n??'〔无名〕'),row[4].split('、').map(s=>s.slice(s.indexOf(') ')+2)));
            assert.deepEqual(m.tabs,['总览','技能','巅峰','雇佣兵','战争计划','过滤器']);
            assert(m.catalog.endsWith('/74415/skilltree_zhCN.json?env=prod&v=2026120301'));
        }
        for (const [key,f] of snapshot.fields) assert.equal(f.count,records.get(key),key);
        console.log('live inventory matches');
    }).catch(e=>{console.error(e); process.exitCode=1;});
}
