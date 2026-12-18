// node test/performance/check-equipment-perf.cjs [runs.jsonl] [equipment-baseline.json]
// Scan times are milliseconds since the start of each replay or each live hover.
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const tests = join(__dirname, '../baselines');
const read = path => readFileSync(path, 'utf8').trim();
const [records, cases] = process.argv.slice(2);
const [live, ...runs] = read(records || join(tests, 'equipment-08-perf.jsonl')).split(/\r?\n/).map(JSON.parse);
const truth = JSON.parse(read(cases || join(tests, 'equipment-baseline.json')))
    .flatMap(({ id, split, cards }) => cards.map(({ rows }, i) => ({
        id, split, role: i ? 'equipped' : 'hovered', rows: rows.length,
    })));
assert.equal(truth.length, 12);
assert.equal(truth.reduce((n, side) => n + side.rows, 0), 27);
assert.equal(truth.filter(side => !side.rows).length, 3);

function stats(values) {
    assert(values.length && values.every(ms => Number.isFinite(ms) && ms >= 0));
    const times = [...values].sort((a, b) => a - b);
    const rank = p => Number(times[Math.ceil(p * times.length) - 1].toFixed(3));
    return { n: times.length, p50: rank(.5), p95: rank(.95), over300: times.filter(t => t > 300).length };
}

assert.equal(live.phase, 'live');
assert.equal(live.scans.length, 28);
const focus = [], worn = [];
for (const [i, s] of live.scans.entries()) {
    assert.equal(s.scan, i + 1);
    // The worker can start before the UI records its dispatch timestamp.
    assert(s.dispatch <= s.ready && s.init + s.read <= s.ready && s.ready <= s.total);
    if (s.side === 0) {
        assert(s.first <= s.dispatch);
        focus.push({ ...s, wait: s.dispatch - s.first });
    } else {
        assert.equal(s.side, 1);
        assert.equal(live.scans[i - 1].side, 0);
        worn.push({ ...s, gap: s.dispatch - live.scans[i - 1].ready });
    }
}
assert.equal(focus.length, 15);
assert.equal(worn.length, 13);
console.log('Live before changes', stats(live.scans.map(s => s.total)), 'first', focus[0]);
for (const [side, group, field] of [['focus', focus, 'wait'], ['equipped', worn, 'gap']]) {
    for (const key of [side === 'focus' ? 'first' : 'dispatch', field, 'read', 'total']) {
        console.log('Live warm', side, key, stats(group.slice(1).map(s => s[key])));
    }
}

function checkRun({ phase, variant, run, sides, browse, totals, reenter }) {
    assert.equal(sides.length, truth.length);
    const cold = [], warm = [], gaps = [], delays = [];
    for (const [i, side] of sides.entries()) {
        const expected = truth[i];
        for (const key of ['id', 'split', 'role']) assert.equal(side[key], expected[key]);
        assert.equal(side.cold, ['pants-legacy', 'smith'].includes(side.id));
        assert.equal(side.ok, true);
        assert.equal(side.timeout, false);
        assert.equal(side.flickers, 0);
        assert.deepEqual(side.extra, []);
        assert.deepEqual(side.miss_y, []);
        assert.equal(side.scans_ms.length, 1);
        const [s] = side.scans_ms;
        assert.equal(s.applied, true);
        for (const field of ['queue', 'init', 'ocr', 'match', 'dispatch', 'delivered']) {
            assert(Number.isFinite(s[field]) && s[field] >= 0);
        }
        assert(s.dispatch < s.delivered && s.delivered <= 1200);
        if (!expected.rows) {
            assert.equal(side.ready_ms, null);
            assert.equal(s.issue, 'NoTarget');
            continue;
        }
        assert.equal(side.ready_ms, s.delivered);
        (side.cold ? cold : warm).push(side.ready_ms);
        if (side.role === 'equipped') {
            const first = sides[i - 1];
            assert.equal(first.id, side.id);
            const [f] = first.scans_ms;
            // Dispatch was sampled after update returned. Round timing noise down to zero.
            gaps.push(Math.max(0, s.dispatch + s.queue - (f.dispatch + f.queue + f.init + f.ocr + f.match)));
            delays.push(side.ready_ms - first.ready_ms);
        }
    }
    assert.equal(cold.length, 3);
    assert.equal(warm.length, 6);
    assert.equal(delays.length, 3);
    assert.deepEqual(totals, { completed: 10, discarded: 2, rows: 26, blank: 4 });
    assert.equal(browse.length, 12);
    const times = [];
    for (const [i, step] of browse.entries()) {
        assert.equal(step.step, i);
        if (i === 1 || i === 9) {
            assert(step.left > 0 && step.left < 1200 && step.ready === undefined);
            continue;
        }
        assert.equal(step.slot, i % 2 ? '裤子' : '头盔');
        assert.equal(step.rows, i % 2 ? 2 : 3);
        assert.equal(step.dx, (i % 2 === 0) === (i < 6) ? 0 : -600);
        assert(step.ready > 0 && step.ready < 1200);
        times.push(step.ready);
    }
    assert.equal(times.length, totals.completed);
    if (variant === 'baseline') assert.deepEqual(reenter, []);
    else {
        assert.deepEqual(reenter.map(r => r.round), [1, 2]);
        assert(reenter[0].prewarm > 0);
        assert.equal(reenter[1].prewarm, null);
        for (const r of reenter) assert(r.ready > 0 && r.ready < 1200 && r.ocr > 0 && r.queue >= 0);
    }
    const budget = stats(cold).p95 <= 355.459 && stats(warm).p95 <= 410.179;
    console.log(phase, variant, run, { cold: stats(cold), warm: stats(warm), budget,
        first: times[0], reenter: reenter.map(r => [r.ready, r.prewarm]) });
    // The initial, non-interleaved pilot includes a baseline budget miss.
    if (phase === 'serial') assert(budget, '02 P95 regression');
    return { warm, delays, gaps, browseWarm: times.slice(1) };
}

assert.equal(runs.length, 10);
for (const phase of ['pilot', 'serial']) {
    const variants = phase === 'pilot' ? ['baseline', 'prepare'] : ['baseline', 'prepare', 'paired'];
    for (const variant of variants) {
        const group = runs.filter(r => r.variant === variant && r.phase === phase);
        assert.deepEqual(group.map(r => r.run), [1, 2]);
        const measured = group.map(checkRun);
        for (const key of Object.keys(measured[0])) {
            console.log(phase, variant, key, stats(measured.flatMap(r => r[key])));
        }
    }
}
