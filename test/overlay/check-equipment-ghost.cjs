// Segment the two redacted 08 row traces. In the reduced files missing-rail
// frames were removed, so a separated candidate is a signature to investigate,
// never a production detection rule. Card 0 may have no readable marked row.
const { readFileSync, existsSync } = require('node:fs');
const { join } = require('node:path');
const assert = require('node:assert/strict');

const groups = [];
const read = path => readFileSync(path, 'utf8').trim().split(/\r?\n/).map(JSON.parse);
for (const run of ['a', 'b']) {
    const file = 'equipment-08-row-' + run + '.jsonl';
    const local = join(__dirname, file);
    const events = read(process.argv[2] ? join(process.argv[2], file)
        : existsSync(local) ? local : join(__dirname, '../baselines', file));
    let now = [], index = 0;
    for (const e of events) {
        if (e.event === 'hover') now = [];
        now.push(e);
        if (e.event !== 'hover_end') continue;
        const scans = now.filter(x => x.event === 'scan');
        const done = now.filter(x => x.event === 'scan_done');
        const presented = now.filter(x => x.event === 'present');
        assert.equal(scans.length, presented.length);
        if (!presented.length) continue;
        assert.equal(presented.length, 2);
        if (++index === 1) continue; // first pair per run is cold
        const frames = e.scanner_frames;
        const first = frames[0]?.candidate_since_ms;
        const late = frames.find(f => f.candidate_since_ms - first > 100);
        const tag = run.toUpperCase() + index;
        groups.push({tag, early: !!late, frames: [first,late?.candidate_since_ms],
            sides: [0,1].map(card => {
                const p = presented.find(x => x.card === card);
                const s = scans.find(x => x.scan === p.scan);
                const d = done.find(x => x.scan === p.scan);
                assert(d.current_generation && d.changed && d.card === card);
                assert(s.hover_ms < d.ready_ms && d.ready_ms < p.ms);
                const gap = card === 1 ? s.hover_ms + d.queue_ms
                    - done.find(x => x.card === 0).ready_ms : null;
                // Dispatch is traced just after enqueue. Gap is an upper estimate.
                return { dispatch:s.hover_ms, queue:d.queue_ms, gap, ocr:d.ocr_ms,
                    draw:p.draw_ms, tail:p.ms-d.ready_ms, total:p.ms, read:p.readable_ms,
                    readToDispatch:p.readable_ms == null ? null : s.hover_ms-p.readable_ms,
                    readToSubmit:p.readable_ms == null ? null : p.ms-p.readable_ms };
            })});
    }
    assert.equal(index,13);
}
const early = groups.filter(x => x.early);
console.log(early.map(x => [x.tag,...x.frames]));
if (!process.argv[2]) assert.deepEqual(early.map(x=>x.tag),['A4','A6','A12','A13','B4','B12']);
function stats(rows, key) {
    const v = rows.map(x => x[key]).filter(Number.isFinite).sort((a,b) => a-b);
    if (!v.length) return null;
    return [v.length,...[.5,.95].map(q=>+v[Math.ceil(q*v.length)-1].toFixed(1))];
}
for (const card of [0,1]) {
    for (const [kind, group] of [['all',groups],['early',early],['others',groups.filter(x=>!x.early)]]) {
        const rows = group.map(x=>x.sides[card]);
        if (rows.length) console.log(card,kind,Object.fromEntries(Object.keys(rows[0]).map(k=>[k,stats(rows,k)])));
    }
}


// A fresh pointer segment did not always make the game's white selection move.
// Score those gestures as failures first. Also check every actual tooltip
// against the same frozen annotations after the within-cell nudges.
const {extract,check} = require('./check-equipment-browse.cjs');
const truth = require('../baselines/equipment-08-row.json');
for (const [tag, retries] of [['c',[6]],['d',[7,13]]]) {
    const events = read(join(__dirname, '../baselines/equipment-08-row-'+tag+'.jsonl'));
    const data = extract(events);
    assert.deepEqual(data.errors, []);
    const first = [], actual = [], failed = [];
    let n = 0;
    for (const [i,t] of truth.entries()) {
        const g = data.groups[n++];
        first.push(g);
        if (retries.includes(i)) {
            assert.deepEqual(g.submitted, []);
            assert.equal(g.hidden,false);
            assert(g.duration > 1200);
            failed.push([t.label, g.duration]);
            actual.push(data.groups[n++]);
        } else actual.push(g);
    }
    assert.equal(n,data.groups.length);
    const attempt = check({...data, groups:first},truth);
    assert.equal(attempt.timeouts,2*failed.length);
    assert.equal(attempt.ready,22-attempt.timeouts);
    assert.equal(attempt.extras,0);
    for (const e of attempt.errors) {
        assert(retries.some(i=>e.startsWith((i+1)+' '+truth[i].label+' missing')));
    }
    const final = check({...data, groups:actual},truth);
    assert.deepEqual(final.errors,[]);
    assert.deepEqual([final.ready,final.negatives,final.rows,final.sockets.rows,final.sockets.zeros],
        [22,4,49,12,24]);
    const brief = gs => {
        const good = gs.slice(2,-1).flatMap((g,i)=>g.submitted.filter(v=>
            truth[i+2].cards.find(c=>c[0]===v.side)[3].length>0));
        return {hot:stats(good,'ms'), slow:good.filter(v=>v.ms>300).length,
            max:Math.max(...good.map(v=>v.ms)), dispatch:stats(good,'dispatch')};
    };
    const initial = events.filter(e=>e.event==='hover_end').flatMap(e=>e.initial);
    const opened = initial.filter(([ms,x,,since])=>ms<130 && x!=null && since!=null);
    assert.equal(opened.length,0);
    console.log(tag, {failed, cold:actual[1].submitted.map(v=>v.ms), first:brief(first),
        afterNudge:brief(actual), missedRows:attempt.missed, confirmed:final.rows,
        runes:final.sockets.rows, cancelled:data.discarded, scans:data.scans});
}
// E is a new cold pair followed by three swaps, with the same annotations.
{
    const events = read(join(__dirname, '../baselines/equipment-08-row-e.jsonl'));
    const data = extract(events);
    const ref = [truth[0], {...truth[3],hidden:false}, truth[4], ...truth.slice(12)];
    const test = check(data, ref);
    assert.deepEqual(test.errors, []);
    assert.deepEqual([test.ready,test.rows,test.sockets.rows,test.timeouts,test.extras],[8,22,12,0,0]);
    const restores = events.filter(e=>e.event==='hover_recovered');
    assert.equal(restores.length,1);
    const i=events.indexOf(restores[0]);
    const end=events.slice(i).find(e=>e.event==='hover_end');
    assert.deepEqual(end.point,truth[4].point);
    const k=end.initial.findIndex(([ms,x,,since])=>x!=null && ms===since && ms<100);
    assert(k>=0);
    assert(end.initial.slice(k+1,k+3).every(([,x,y])=>x==null && y==null));
    const next=end.initial.slice(k+3).find(([,x,,since])=>x!=null && since!=null);
    const last=data.groups.at(-2).submitted;
    assert(restores[0].ms>0 && restores[0].ms<=220 && restores[0].ms<next[0]);
    assert(last.every(v=>v.frame>next[0]));
    console.log('e',{restore:restores[0].ms,fresh:next[0],chest:last.map(v=>v.ms),
        hot:stats(data.groups.slice(2,-1).flatMap(g=>g.submitted),'ms')});
}
