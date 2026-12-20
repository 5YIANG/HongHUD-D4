const assert = require('node:assert/strict');
const runs = require('../baselines/equipment-hover-live-20261219.json');
const mean = a => +(a.reduce((x, y) => x + y, 0) / a.length).toFixed(2);

assert.equal(runs.map(r => r.version).join(''), 'ACCADCCDCAAC');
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

// Compare the paired blocks independently. D adds faster sampling to C.
for (const block of [runs.slice(0, 4), runs.slice(4, 8), runs.slice(8)]) {
  for (const version of new Set(block.map(r => r.version))) {
    const group = block.filter(r => r.version === version);
    assert.equal(group.length, 2);
    const pairs = group.flatMap(r => r.hovers.filter(h => h[0]));
    const avg = f => mean(pairs.map(h => f(h[0], h[1])));
    for (const [key, card] of pairs.map(h => [h.x, h[0]])) {
      assert.ok(card.prior < card.visible && card.beforeFull < card.full, key);
      assert.ok(card.sourceFrame <= card.scan && card.scan < card.ms);
      if (version === 'A') assert.equal(card.ready, 'stable');
      else {
        assert.equal(card.ready, 'preview');
        assert.ok(card.confirm > card.scan && card.confirm < card.ms);
      }
    }
    console.log(group.map(r => r.name).join('+'), version, pairs.length, {
      ...Object.fromEntries(['prior','visible','read','beforeFull','full','fullGrab','locate',
        'copy','scan','ocr','ms'].map(k => [k, avg(a => a[k])])),
      afterFull: avg(a => a.scan - a.full), afterReadback: avg(a => a.scan - a.sourceFrame),
      both: avg((a, b) => Math.max(a.ms, b.ms)), cpu: mean(group.map(r => r.cpu)),
    });
  }
}
