const assert = require('node:assert/strict');
const runs = require('../baselines/equipment-ocr-live-20261219.json');
const mean = a => +(a.reduce((x, y) => x + y, 0) / a.length).toFixed(2);

assert.equal(runs.map(r => r.version).join(''), 'AEEAEAAE');
for (const r of runs) {
  assert.deepEqual(r.hovers.map(h => h.x), [2243, 2462, 2243, 2462, 2243, 2462]);
  for (const [i, h] of r.hovers.entries()) {
    for (const side of [0, 1]) {
      const card = h[side];
      if (r.rapid && i < 5) {
        assert.equal(card, undefined);
        continue;
      }
      const glove = i % 2 === 1;
      assert.equal(card.slot, glove ? '手套' : '胸甲');
      assert.equal(card.power, glove && side ? 836 : 850);
      const x = glove ? [1915, 1377] : [1695, 1156];
      assert.ok(Math.abs(card.header - x[side]) <= 3);
      assert.equal(card.y.length, glove || side ? 1 : 0);
      if (card.y.length) assert.ok(Math.abs(card.y[0] - (glove ? 584 : 648)) <= 3);
      if (i < 5) assert.ok(card.ms < r.hovers[i + 1].start - h.start);
    }
  }
}

for (const rapid of [false, true]) {
  for (const version of ['A', 'E']) {
    const group = runs.filter(r => r.version === version && r.rapid === rapid);
    assert.equal(group.length, 2);
    const pairs = group.flatMap(r => r.hovers.filter(h => h[0]));
    const avg = f => mean(pairs.map(h => f(h[0], h[1])));
    const stages = ['detection_us', 'recognition_us', 'sampling_us', 'decoding_us'];
    for (const pair of pairs) {
      for (const card of [pair[0], pair[1]]) {
        assert.ok(card.model.batches.length > 0);
        assert.ok(stages.every(k => card.model[k] > 0));
        assert.ok(stages.reduce((sum, k) => sum + card.model[k], 0) <= card.ocr * 1000);
      }
    }
    console.log(version, rapid ? 'rapid' : 'normal', pairs.length, {
      ...Object.fromEntries(stages.map(k => [k, avg(a => a.model[k])])),
      ocr: avg(a => a.ocr), equippedOcr: avg((a, b) => b.ocr),
      scan: avg(a => a.scan), focus: avg(a => a.ms), both: avg((a, b) => Math.max(a.ms, b.ms)),
      cpu: mean(group.map(r => r.cpu)),
    });
  }
}
