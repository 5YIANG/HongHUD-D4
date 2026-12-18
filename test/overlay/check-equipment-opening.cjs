// 08 sorted row and revisits. Keep the same main path and positive sides
// as check-equipment-sort.cjs. A zero-row focus still occupies the worker.
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const path = process.argv[2] || join(__dirname,'../baselines/equipment-08-sorted.jsonl');
const events = readFileSync(path,'utf8').trim().split(/\r?\n/).map(JSON.parse);
const groups = [];
for (const e of events) {
    if (e.event === 'hover') groups.push([]);
    else if (groups.length) groups.at(-1).push(e);
}
assert.equal(groups.length,46);
const hot = [];
for (const group of groups.slice(0,17).concat(groups.slice(26))) {
    const scans = group.filter(e => e.event === 'scan');
    const done = group.filter(e => e.event === 'scan_done');
    const focus = done.find(e => e.card === 0);
    for (const p of group.filter(e => e.event === 'present' && e.rows)) {
        const s = scans.find(e => e.scan === p.scan);
        const d = done.find(e => e.scan === p.scan);
        assert(d.current_generation && d.changed && d.card === p.card);
        assert(Number.isFinite(p.readable_ms) && p.readable_ms <= s.hover_ms && p.ms >= d.ready_ms);
        const row = {
            scan:p.scan, card:p.card,
            readable:p.readable_ms, dispatch:s.hover_ms,
            readToDispatch:s.hover_ms-p.readable_ms,
            queue:d.queue_ms, ocr:d.ocr_ms, after:p.ms-d.ready_ms,
            submit:p.ms, readToSubmit:p.ms-p.readable_ms,
        };
        // hover_ms is logged just after the enqueue, so this is an upper
        // estimate including trace overhead rather than a measured idle gap.
        if (p.card === 1) {
            row.between=Math.max(0,s.hover_ms + d.queue_ms - focus.ready_ms);
        }
        if (s.scanner && p.card === 0) {
            row.waitForDispatch=s.hover_ms-s.scanner.candidate_since_ms;
            assert(['stable', 'deadline', 'fade'].includes(s.scanner.ready));
        }
        hot.push(row);
    }
}
assert.equal(hot.shift().scan,1);
assert.equal(hot.length,30);
const rank = (rows,key,q) => {
    const numbers = rows.map(r => r[key]).sort((a,b) => a-b);
    return +numbers[Math.ceil(numbers.length*q)-1].toFixed(3);
};
assert.equal(rank(hot,'submit',0.95),531.334);
for (const card of [0,1]) {
    const sides=hot.filter(r=>r.card===card);
    assert.equal(sides.length,card===0 ? 13 : 17);
    const keys=Object.keys(sides[0]).filter(k=>k!=='card'&&k!=='scan');
    console.log(card, sides.length, Object.fromEntries(keys.map(k=>
        [k,[rank(sides,k,.50),rank(sides,k,.95)]])));
}
