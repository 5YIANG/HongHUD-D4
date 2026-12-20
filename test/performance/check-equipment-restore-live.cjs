const assert = require('node:assert/strict');
const { runs, experiments } = require('../baselines/equipment-restore-live-20261219.json');
const mean = a => +(a.reduce((x, y) => x + y, 0) / a.length).toFixed(2);

assert.equal(runs.map(r => r.version).join(''), 'ABBADDAADAAD');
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

assert.equal(experiments.length, 12);
assert.equal(experiments.reduce((n, e) => n + e.lines, 0), 204);
for (const method of ['raw', 'invert', 'temporal', 'boost']) {
  const matches = ['text', 'numbers', 'boxes'].map(key => experiments.filter(e => e[method][key]).length);
  console.log(method, matches);
  assert.ok(matches.every(n => n < experiments.length));
}

// A = c526eca, B = wake + faster capture, D = wake + retry scheduling.
for (const block of [runs.slice(0, 4), runs.slice(4, 8), runs.slice(8)]) {
  for (const version of new Set(block.map(r => r.version))) {
    const group = block.filter(r => r.version === version);
    assert.equal(group.length, 2);
    const pairs = group.flatMap(r => r.hovers.filter(h => h[0]));
    for (const { 0: focus } of pairs) {
      assert.ok(focus.sourceFrame <= focus.scan && focus.scan < focus.ms);
      if (focus.ready === 'preview') assert.ok(focus.confirm > focus.scan && focus.confirm < focus.ms);
    }
    const avg = f => mean(pairs.map(h => f(h[0], h[1])));
    console.log(version, pairs.length, {
      cpu: mean(group.map(r => r.cpu)), full: avg(x => x.full),
      dispatch: avg(x => x.scan - x.full), ocr: avg(x => x.ocr),
      delivery: avg(x => x.delivery), equippedDelivery: avg((x, y) => y.delivery),
      afterFull: avg(x => x.ms - x.full), focus: avg(x => x.ms), equipped: avg((x, y) => y.ms),
    });
  }
}
