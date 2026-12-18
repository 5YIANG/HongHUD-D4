const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const root = process.argv[2] ?? path.join(__dirname, '..', 'baselines');
const p = (values, q) => values.slice().sort((a,b) => a-b)[Math.ceil(values.length*q)-1];
const round = n => Math.round(n*1000)/1000;
const all = [], excluded = [];
function read(file) {
    const entries = fs.readFileSync(path.join(root, 'equipment-08-'+file+'.jsonl'), 'utf8')
        .trim().split(/\r?\n/).map(JSON.parse);
    let scans = new Map();
    const records = [];
    for (const e of entries) {
        if (e.event==='hover' || e.event==='hover_end') { scans = new Map(); continue; }
        if (e.event==='scan') scans.set(e.scan, {s:e});
        if (e.event==='scan_done' || e.event==='present') {
            const v = scans.get(e.scan);
            if (!v) continue;
            if (e.event==='scan_done') v.d = e;
            else v.p = e;
        }
        if (e.event!=='scan_done' || e.card!==1) continue;
        const a = scans.get(e.scan-1), b = scans.get(e.scan);
        if (a && b) records.push({a,b});
    }
    const usable=[];
    for (const {a,b} of records) {
        if (!a.p || !b.p || a.d?.card!==0 || b.d?.card!==1 ||
            ![a,b].every(v=> v.d?.changed && v.d.current_generation && v.d.result==='view')) {
            excluded.push([file,a.s.scan,b.s.scan,a.d?.result,b.d?.result]);
            if (a.d?.result==='cancelled' && b.d) {
                const posted=b.d.ready_ms-b.d.match_ms-b.d.ocr_ms-b.d.startup_ms-b.d.queue_ms;
                console.log('cancelled focus, gap to next send', file, a.s.scan, round(posted-a.d.ready_ms));
            }
            continue;
        }
        const d=b.d;
        for (const n of [d.ready_ms,d.match_ms,d.ocr_ms,d.startup_ms,d.queue_ms,a.d.ready_ms]) {
            assert.ok(Number.isFinite(n));
        }
        // Worker timestamps, avoiding main-loop reporting after the send.
        const start=d.ready_ms-d.match_ms-d.ocr_ms-d.startup_ms;
        const queued=start-d.queue_ms;
        const gap=queued-a.d.ready_ms;
        const row = {
            file, scan:d.scan, phase:a.s.scanner?.ready,
            dispatch:b.s.hover_ms, difference:b.s.hover_ms-a.s.hover_ms,
            workerStart:start, focusDone:a.d.ready_ms, queue:d.queue_ms,
            posted:queued, idle:Math.max(0,gap),
            switch:start-a.d.ready_ms, ms:b.p.ms,
        };
        assert.ok(row.switch >= -.004);
        assert.ok(row.posted<=row.dispatch+.004);
        assert.ok(row.ms>=d.ready_ms);
        usable.push(row);
    }
    return usable;
}
function stats(name,rows) {
    const q=k=>[.5,.95,1].map(x=>round(p(rows.map(v=>v[k]),x))).join('/');
    const positives=rows.filter(v=>v.idle>.004);
    const total=positives.reduce((n,v)=>n+v.idle,0);
    console.log(name,rows.length,'scheduled',q('dispatch'),'spacing',q('difference'),'queue',q('queue'),
        'switch',q('switch'),'beforeSend',q('idle'),'positive',positives.length,'total',round(total),
        'mean',round(total/rows.length),'<=300 before/after',
        rows.filter(v=>v.ms<=300).length,rows.filter(v=>v.ms-v.idle<=300).length);
    return rows;
}
for (const c of 'abcde') all.push(...stats(c,read('row-'+c)));
assert.equal(all.filter(v=>v.idle>.004).length,3);
assert.equal(all.length,55);
stats('a-e',all);
stats('stable',all.filter(v=>v.phase==='stable'));
stats('fade',all.filter(v=>v.phase==='fade'));
for (const file of ['eternal-flail','pair-effect','row-f']) stats(file,read(file));
for (const r of all.filter(v=>v.file==='row-e'||v.idle>.004)) {
    console.log(r.file,r.scan,r.phase,'focusEnd/queued/equippedStart/wait/idle/present',
        [r.focusDone,r.posted,r.workerStart,r.queue,r.idle,r.ms].map(round).join('/'));
}
assert.deepEqual(excluded,[['row-c',27,28,'cancelled','view']]);
console.log('excluded',excluded);
