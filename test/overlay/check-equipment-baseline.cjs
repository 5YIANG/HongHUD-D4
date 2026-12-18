// Reduce D4_AFFIX_TRACE from the frozen smith comparison route, or check the saved runs.
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const tests = join(__dirname, '../baselines');
const load = path => readFileSync(path, 'utf8').trim().split(/\r?\n/).map(line=>JSON.parse(line));
const cases = [
    // cursor, left and right crop x, expected game-pixel row centers from the game UI
    [[2018,1013], [877,1425], [[679,714],[]]],
    [[1722,1011], [596,1140], [[362,398],[402]]],
    [[1945,1018], [810,1350], [[483,519],[523,587]]],
];
const round = n => Number.isFinite(n) ? +n.toFixed(3) : null;
function reduce(file,run) {
    const moves = [];
    for (const e of load(file)) {
        if (e.event === 'hover') moves.push([]);
        if (moves.length) moves.at(-1).push(e);
    }
    // Initial position is not a user action. A different route needs its own annotations.
    assert.equal(moves.length, cases.length+2);
    const result = [];
    for (const [index,[pointer,xs,truth]] of cases.entries()) {
        const events = moves[index+1];
        assert.deepEqual(events[0].point,pointer);
        const end = events.at(-1);
        assert.equal(end.event,'hover_end');
        assert(end.ms >= 1200);
        const scans = events.filter(e=>e.event==='scan_done');
        const submitted = events.filter(e=>e.event==='present');
        const closest = x => Math.abs(x-xs[0]) < Math.abs(x-xs[1]) ? 0 : 1;
        const done = n => scans.find(e=>e.scan===n);
        for (const [i,x] of xs.entries()) {
            const frames = end.scanner_frames;
            const first = frames.find(f=>[f.located,f.equipped].some(b=>b && Math.abs(b[0]-x)<50));
            const views = submitted.filter(e=>closest(done(e.scan).crop[0])===i);
            const v = views[0];
            const scan = v && done(v.scan);
            const sent = scan && events.find(e=>e.event==='scan' && e.scan===scan.scan);
            const ok = views.length===1 && Math.abs(scan.crop[0]-x)<50 && scan.current_generation &&
                v.slot==='胸甲' && v.ms<=1200 && v.rows===truth[i].length &&
                v.row_centers.every((y,k)=>Math.abs(y-truth[i][k])<=8);
            result.push({run, step:index+1, side:i===0?'left':'right', expected:truth[i],
                centers:v?.row_centers??[], submissions:views.length, ok, timeout:!v||v.ms>1200,
                attempts:scans.filter(s=>closest(s.crop[0])===i).length,
                crop:scan?.crop, readable:round(v?.readable_ms),
                locate:round(first && first.started_ms+first.locate_ms),
                frame:round(sent?.frame_ms), dispatch:round(sent?.hover_ms),
                queue:round(scan?.queue_ms), init:round(scan?.startup_ms),
                ocr:round(scan?.ocr_ms), match:round(scan?.match_ms), delivery:round(scan?.result_delivery_ms),
                draw:round(v?.draw_ms), submit:round(v?.ms), age:round(v?.ms-sent?.frame_ms)});
        }
    }
    const blank = moves.at(-1);
    assert.deepEqual(blank[0].point,[2290,1228]);
    assert(blank.some(e=>e.event==='hidden') && !blank.some(e=>e.event==='present'));
    return result;
}
function stats(rows, field) {
    const ms = rows.map(r=>r[field]).filter(Number.isFinite).sort((a,b)=>a-b);
    const rank = p => ms[Math.ceil(ms.length*p)-1] ?? null;
    return {expected:rows.length, measured:ms.length, p50:rank(.5), p95:rank(.95),
        over300:ms.filter(t=>t>300).length};
}
if (process.argv.length > 2) {
    process.argv.slice(2).forEach((file,i)=>{
        for (const record of reduce(file,i+1)) console.log(JSON.stringify(record));
    });
} else {
    const live = load(join(tests,'equipment-live-runs.jsonl'));
    const replay = load(join(tests,'equipment-baseline-runs.jsonl')).filter(e=>e.id);
    const annotations = JSON.parse(readFileSync(join(tests,'equipment-baseline.json'),'utf8'));
    for (const run of [1,2]) {
        const game = live.filter(e=>e.run===run);
        const offline = replay.filter(e=>e.run===run);
        assert.equal(game.length,6);
        assert.deepEqual(offline.map(e=>[e.id,e.role]), annotations.flatMap(c=>
            c.cards.map((_,i)=>[c.id,i?'equipped':'hovered'])));
        for (const [i,e] of game.entries()) {
            assert.equal(e.step,1+Math.floor(i/2));
            assert.equal(e.side,i%2?'right':'left');
            assert.deepEqual(e.expected,cases[e.step-1][2][i%2]);
            assert(e.ok && !e.timeout && e.submissions===1);
            assert.equal(e.centers.length,e.expected.length);
            assert(e.centers.every((y,j)=>Math.abs(y-e.expected[j])<=8));
        }
        console.log('run',run,'replay misses',offline.reduce((n,r)=>n+r.miss_y.length,0),
            'extra',offline.reduce((n,r)=>n+r.extra.length,0),'timeouts',offline.filter(r=>r.timeout).length);
        for (const cold of [true,false]) {
            const targets = offline.filter(e=>e.cold===cold && annotations.find(c=>c.id===e.id).cards[e.role==='hovered'?0:1].rows.length);
            console.log(cold?'cold':'warm', 'replay',stats(targets.map(e=>e.ok?e:{}),'ready_ms'),
                'live', stats(game.filter(e=>e.expected.length && (e.step===1)===cold),'submit'));
        }
    }
    const warm = live.filter(e=>e.step!==1);
    for(const field of ['readable','locate','dispatch','queue','ocr','match','delivery','draw','submit','age']) {
        console.log(field,stats(warm,field));
    }
}
