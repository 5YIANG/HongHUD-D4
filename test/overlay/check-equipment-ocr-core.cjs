const fs = require('node:fs');
const assert = require('node:assert/strict');
const path = require('node:path');
const root = process.argv[2] || path.join(__dirname, '..', 'baselines');
const read = (file) => fs.readFileSync(path.join(root, file), 'utf8').trim().split(/\r?\n/).map(JSON.parse);
const mean = a => a.reduce((x,y)=>x+y,0)/a.length;
const p = (a, q) => a.slice().sort((x,y)=>x-y)[Math.ceil(a.length*q)-1];
const round = n => Math.round(n*1000)/1000;
const summary = a => [mean(a),p(a,.5),p(a,.95)].map(round).join('/');
let original;
for(const prefix of ['confirm', 'solo']) {
console.log(prefix);
const rows = read(`equipment-08-ocr-${prefix}.jsonl`);
const baseline = rows.slice(0,16);
original ??= baseline.map(v=>v.hash);
assert.deepEqual(baseline.map(v=>v.hash), original);
assert.equal(rows.length, 8*3*16);
assert.equal(baseline.reduce((sum,v)=>sum+v.n,0),331);
for (const [i,v] of rows.entries()) {
    assert.equal(v.i,i%16);
    assert.equal(v.r,Math.floor(i/16)%3);
    assert.equal(v.mode,'ABBABAAB'[Math.floor(i/48)]);
    assert.equal(v.hash,baseline[v.i].hash);
    assert.equal(v.n,baseline[v.i].n);
    assert.equal(v.side,baseline[v.i].side);
    assert.equal(v.fallback,false);
    assert.ok(v.ms>=v.parts.reduce((x,y)=>x+y,0)-.001);
}
for(const mode of ['A','B']) {
    const hot = rows.filter(r=>r.mode===mode&&r.r>0);
    assert.equal(hot.length,128);
    const pair = hot.flatMap((v,i)=>v.side?[v.ms+hot[i-1].ms]:[]);
    assert.equal(pair.length,48);
    const model = hot.map(v=>v.parts[1]+v.parts[4]);
    const sampling = hot.map(v=>v.parts[0]+v.parts[3]);
    const cpu = rows.filter(v=>v.mode===mode&&v.cpu).map(v=>v.cpu/48);
    assert.equal(cpu.length,4);
    console.log(mode, 'mean/p50/p95', JSON.stringify({
        total:summary(hot.map(v=>v.ms)), pair:summary(pair),
        model:summary(model), outside:summary(hot.map((v,i)=>v.ms-model[i])),
        sampling:summary(sampling),decode:summary(hot.map(v=>v.parts[5])),
        cpuAllRounds:round(mean(cpu)),modelPercentage:round(100*mean(model)/mean(hot.map(v=>v.ms))),
    }));
}
}
const e = read('equipment-08-row-e.jsonl');
for(const v of e.filter(v=>v.event==='present'&&v.scan>2)) {
    const s=e.find(r=>r.event==='scan'&&r.scan===v.scan);
    const done=e.find(r=>r.event==='scan_done'&&r.scan===v.scan);
    console.log(v.scan, 'readable/dispatch/OCR/present/budgetWithoutQueueOrOCR', [v.readable_ms,s.hover_ms,done.ocr_ms,v.ms,round(300-v.ms+done.ocr_ms+done.queue_ms)].join('/'));
}
