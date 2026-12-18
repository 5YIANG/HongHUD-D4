// Validate the release regression from the repository root or an explicit
// file. Each line describes one independent run with its own warmup.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');

const file = process.argv[2] || path.join(__dirname, '../baselines/equipment-08-interrupt.jsonl');
const runs = fs.readFileSync(file, 'utf8').trim().split(/\r?\n/).map(JSON.parse);
assert.deepEqual(runs.map(r => r.run), [1, 2, 3, 4, 5, 6, 7, 8]);
assert.equal(runs.map(r => r.id).join(''), 'ABBABAAB');
const valid = n => typeof n === 'number' && Number.isFinite(n) && n > 0;
for (const run of runs) {
    assert(valid(run.cpu));
    const all = [run.cold, ...run.samples];
    assert.deepEqual(all.map(s => s.interrupt), [0, 20, 0, 55, 20, 0, 55, 20, 55]);
    for (const [index, s] of all.entries()) {
        assert.equal(s.step, index);
        assert.equal(s.slot, index % 2 ? '头盔' : '胸甲');
        assert.deepEqual(s.rows, index % 2 ? [2, 1] : [2, 2]);
        assert(valid(s.focus_ms) && valid(s.pair_ms) && s.focus_ms <= s.pair_ms);
        assert.equal(s.ocr_ms.length, 2);
        assert(s.ocr_ms.every(valid));
        assert.equal(s.stale, s.interrupt ? (run.id === 'A' ? 'view' : 'cancelled') : null);
        if (s.interrupt) assert(valid(s.stale_ms));
        else assert.equal(s.stale_ms, null);
    }
}
function percentiles(numbers) {
    numbers.sort((a, b) => a - b);
    return [0.5, 0.95].map(p => numbers[Math.ceil(numbers.length * p) - 1]);
}
for (const version of ['A', 'B']) {
    const group = runs.filter(r => r.id === version);
    const warm = group.flatMap(r => r.samples);
    console.log(version, '整程进程 CPU 毫秒均值', (group.reduce((a, r) => a + r.cpu, 0) / group.length).toFixed(3));
    for (const [label, samples] of [
        ['冷启动', group.map(r => r.cold)],
        ['热双卡', warm.filter(s => !s.interrupt)],
        ['快速换物', warm.filter(s => s.interrupt)],
        ['20 ms', warm.filter(s => s.interrupt === 20)],
        ['55 ms', warm.filter(s => s.interrupt === 55)],
    ]) {
        console.log(version, label, {
            count: samples.length,
            focus_ms: percentiles(samples.map(s => s.focus_ms)),
            both_ms: percentiles(samples.map(s => s.pair_ms)),
            over300: samples.filter(s => s.pair_ms > 300).length,
            obsolete_ms: samples[0].interrupt ? percentiles(samples.map(s => s.stale_ms)) : null,
        });
    }
}
