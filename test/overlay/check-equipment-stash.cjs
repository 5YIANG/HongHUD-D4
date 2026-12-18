// Recompute each annotated side of both runs. An optional argument supplies
// the two-run JSONL from another build without replacing the saved evidence.
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const tests = join(__dirname, '../baselines');
const read = path => readFileSync(path, 'utf8').trim();
const load = path => read(path).split(/\r?\n/).map(line => JSON.parse(line)).filter(e => e.id);
const before = load(join(tests, 'equipment-baseline-runs.jsonl'));
const after = load(process.argv[2] || join(tests, 'equipment-08-stash-runs.jsonl'));
const annotations = JSON.parse(read(join(tests, 'equipment-baseline.json')));
const truth = annotations.flatMap(({ id, split, cards }) =>
    cards.map(({ rows }, i) => ({ id, split, role: i ? 'equipped' : 'hovered', rows })));
assert.equal(truth.length, 12);
assert.equal(before.length, 2 * truth.length);
assert.equal(after.length, before.length);

function summary(rows) {
    const times = rows.filter(e => e.ok).map(e => e.ready_ms).sort((a, b) => a - b);
    assert(times.length && times.every(t => Number.isFinite(t) && t > 0 && t <= 1200));
    const rank = p => times[Math.ceil(times.length * p) - 1];
    return { exact: times.length, expected: rows.length, p50: rank(.5), p95: rank(.95),
        over300: times.filter(t => t > 300).length };
}

for (const run of [1, 2]) {
    const events = after.filter(e => e.run === run);
    const base = before.filter(e => e.run === run);
    assert.equal(events.length, truth.length);
    assert.equal(base.length, truth.length);
    let rows = 0, negatives = 0;
    for (const [i, event] of events.entries()) {
        const expected = truth[i];
        for (const field of ['id', 'split', 'role']) {
            assert.equal(event[field], expected[field]);
            assert.equal(base[i][field], expected[field]);
        }
        assert.equal(event.cold, base[i].cold);
        assert.equal(event.ok, true);
        assert.equal(event.timeout, false);
        assert.equal(event.flickers, 0);
        assert.deepEqual(event.extra, []);
        assert.deepEqual(event.miss_y, []);
        if (expected.rows.length) {
            assert(event.ready_ms > 0 && event.ready_ms <= 1200);
            rows += expected.rows.length;
        } else {
            assert.equal(event.ready_ms, null);
            assert.equal(event.scans_ms.at(-1).issue, 'NoTarget');
            negatives++;
        }
        if (event.id === 'pad-stash') {
            assert.deepEqual(base[i].miss_y, expected.rows.map(([y]) => y));
            console.log(run, event.id, event.role, event.ready_ms, 'ms');
        }
    }
    assert.equal(rows, 27);
    assert.equal(negatives, 3);
    console.log({ run, rows, negatives });
    for (const cold of [true, false]) {
        const actual = summary(events.filter((e, i) => e.cold === cold && truth[i].rows.length));
        const limit = cold ? 355.459 : 410.179;
        console.log(cold ? 'cold' : 'warm', actual);
        assert(actual.p95 <= limit, 'P95 outside the 02 replay budget');
    }
}
