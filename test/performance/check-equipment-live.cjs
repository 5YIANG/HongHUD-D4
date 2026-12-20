const assert = require('node:assert/strict');
const runs = require('../baselines/equipment-live-20261219.json');
const mean = xs => xs.reduce((a, b) => a + b, 0) / xs.length;
const fixed = n => Number(n.toFixed(2));
const percentile = (xs, p) => [...xs].sort((a, b) => a - b)[Math.ceil(xs.length * p) - 1];

// Validate this capture only. Do not impose its FPS on other machines.
assert.equal(runs.map(r => r.intraThreads).join(''), '466464464664');
for (const r of runs) {
  assert.equal(r.dropped, 0);
  assert.equal(r.displayMs.length, r.submitMs.length);
  assert.ok(r.displayMs.length > 120 && r.displayMs.every(ms => ms > 0));
  assert.deepEqual(r.hovers.map(h => h.x), [2243, 2462, 2243, 2462, 2243, 2462]);
  assert.equal(r.firstScanMs.length, 6);
  assert.equal(r.focusOcrMs.length, r.windowMs < 3000 ? 1 : 6);
  r.hovers.forEach((h, i) => {
    for (const side of [0, 1]) {
      const card = h[side];
      if (r.windowMs < 3000 && i < 5) {
        assert.equal(card, undefined);
        continue;
      }
      assert.equal(card.slot, i % 2 ? '手套' : '胸甲');
      assert.equal(card.power, i % 2 && side ? 836 : 850);
      if (i % 2) assert.equal(card.rows, 1);
      if (i < 5) assert.ok(card.ms < r.hovers[i + 1].start - h.start);
    }
  });
}
for (const rapid of [false, true]) {
  for (const threads of [4, 6]) {
    const group = runs.filter(r => (r.windowMs < 3000) === rapid && r.intraThreads === threads);
    const frames = group.flatMap(r => r.displayMs);
    const gloves = group.flatMap(r => r.hovers.filter(h => h[0]?.slot === '手套'));
    const cpu = key => fixed(mean(group.map(r => 100 * r[key] / r.windowMs / 24)));
    console.log({
      rapid, threads, intervals: frames.length, fps: fixed(1000 / mean(frames)),
      frameMs: fixed(mean(frames)), p99Ms: fixed(percentile(frames, .99)),
      gameCpu: cpu('gameCpuMs'), overlayCpu: cpu('overlayCpuMs'),
      scanMs: fixed(mean(group.flatMap(r => r.firstScanMs.slice(rapid ? -1 : 0)))),
      ocrMs: fixed(mean(group.flatMap(r => r.focusOcrMs))),
      gloveMs: fixed(mean(gloves.map(h => h[0].ms))),
      equippedMs: fixed(mean(gloves.map(h => h[1].ms))),
    });
  }
}
