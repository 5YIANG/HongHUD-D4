// Paired offscreen redraws, not live UpdateLayeredWindow timings.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { join } = require('node:path');
const data = process.argv[2] || join(__dirname, '../baselines/equipment-08-draw.json');
const runs = JSON.parse(fs.readFileSync(data, 'utf8'));
const expected = ['ABBA'+'BAAB', 'BAAB'+'ABBA'];
function stats(values) {
    const a = values.toSorted((a,b)=>a-b);
    const rank = p=>+a[Math.ceil(p*a.length)-1].toFixed(3);
    return {n:a.length,p50:rank(.5),p95:rank(.95),p99:rank(.99),max:rank(1)};
}
assert.equal(runs.length,2);
for (const [i,run] of runs.entries()) {
    assert.equal(run.blocks.map(b=>b.version).join(''),expected[i]);
    assert.equal(run.pixelsIdentical,40);
    assert(run.blocks.every(b=>b.ms.length===36 && b.ms.every(n=>Number.isFinite(n)&&n>0)));
    for (const version of ['A','B']) {
        const values=run.blocks.filter(b=>b.version===version).flatMap(b=>b.ms);
        const results={all:stats(values)};
        for(const [index,role] of ['reading','focus','equipped'].entries())
            results[role]=stats(values.filter((_,j)=>j%3===index));
        console.log(run.label,version,results);
    }
}


const { extract, check } = require('./check-equipment-browse.cjs');
const truth = require('../baselines/equipment-08-row.json');
const ref = [truth[0], {...truth[3],hidden:false}, truth[4], ...truth.slice(12)];
for (const id of ['e', 'f']) {
    const events = fs.readFileSync(join(__dirname, '../baselines/equipment-08-row-'+id+'.jsonl'), 'utf8')
        .trim().split(/\r?\n/).map(JSON.parse);
    const data = extract(events);
    const report = check(data,ref);
    assert.deepEqual(report.errors, []);
    assert.deepEqual([report.ready,report.rows,report.sockets.rows,report.timeouts,report.extras],[8,22,12,0,0]);
    const shown = events.filter(e => e.event==='present');
    const hot = shown.slice(2);
    console.log(id, {draw:stats(shown.map(s=>s.draw_ms)),hotDraw:stats(hot.map(s=>s.draw_ms)),
        hot:stats(hot.map(s=>s.ms)),slow:shown.filter(s=>s.ms>300).length,
        fromReadable:stats(shown.map(s=>s.ms-s.readable_ms))});
    if (id==='f') {
        const comparisons = events.filter(e=>e.event==='comparison');
        assert.equal(comparisons.length,1);
        assert.equal(comparisons[0].overlap,false);
        assert.deepEqual(comparisons[0].changes.slice(1),[
            '持平  怒气回复','增加 1197  生命上限','减少 277  点全元素抗性']);
        assert.ok(events.slice(events.indexOf(comparisons[0])).some(e=>e.event==='hidden'));
    }
}
