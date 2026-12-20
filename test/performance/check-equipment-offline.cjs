// Replay timings are in microseconds. The two readings of a crop run
// through both models, including the second pass on a previously seen shape.
const assert = require('node:assert/strict');
const results = require('../baselines/equipment-offline-20261219.json');
const mean = a => a.reduce((x, y) => x + y, 0) / a.length;
const p95 = a => [...a].sort((x, y) => x - y)[Math.ceil(.95 * a.length) - 1];
const samples = run => run.timing.map(([file, side]) => [file, side]);

assert.equal(results.ocr.map(r => r.version).join(''), 'ABBABAAB');
for (const run of results.ocr) {
  assert.equal(run.lines, 245);
  assert.equal(run.digest, results.ocr[0].digest);
  assert.equal(run.timing.length, 12);
  assert.deepEqual(samples(run), samples(results.ocr[0]));
  for (const [, , first, second, detectorMs] of run.timing) {
    assert.ok(first > 0 && second > 0 && detectorMs > 0 && detectorMs * 1000 <= first);
  }
}
for (const report of results.holdout) {
  assert.equal(report.extra_rows + report.miss_rows + report.timeouts, 0);
  assert.equal(report.confirmed, report.no_target);
  for (const side of [report.cold, report.warm]) assert.equal(side.exact, side.expected);
}
for (const version of 'AB') {
  const runs = results.ocr.filter(r => r.version === version);
  const rows = runs.flatMap(r => r.timing);
  const all = rows.flatMap(([, , first, second]) => [first / 1000, second / 1000]);
  const stats = {
    count: all.length, meanMs: mean(all), p95Ms: p95(all),
    firstMs: mean(rows.map(r => r[2])) / 1000,
    repeatMs: mean(rows.map(r => r[3])) / 1000,
    firstDetectorMs: mean(rows.map(r => r[4])),
    processCpuMs: mean(runs.map(r => r.cpuMs)),
    processPeakMiB: mean(runs.map(r => r.peakMiB)),
  };
  for (const mode of ['composed', 'single']) {
    const switches = results[mode].filter(r => r.version === version);
    assert.equal(switches.length, mode === 'single' ? 4 : 2);
    stats[mode + 'MeanP50Ms'] = mean(switches.map(r => r.p50Ms));
    stats[mode + 'MeanP95Ms'] = mean(switches.map(r => r.p95Ms));
  }
  console.log(version, stats);
}
