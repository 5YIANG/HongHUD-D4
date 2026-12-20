const assert = require('node:assert/strict');
const runs = require('../baselines/equipment-fade-live-20261219.json');
const mean = a => +(a.reduce((x, y) => x + y, 0) / a.length).toFixed(2);

assert.equal(runs.map(r => r.version).join(''), 'ABBABAABCAACACCACAAC');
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
  for (const version of ['A', 'B', 'C']) {
    const group = runs.filter(r => r.version === version && r.rapid === rapid);
    if (!group.length) continue;
    const pairs = group.flatMap(r => r.hovers.filter(h => h[0]));
    const avg = f => mean(pairs.map(h => f(h[0], h[1])));
    const gloves = pairs.filter(h => h[0].slot === '手套');
    const fields = ['prior','visible','preceding','read','beforeFull','full','grab','scan','queue','ocr','ms'];
    for (const h of pairs) {
      assert.equal(h[0].ready, 'stable');
      for (const key of fields) assert.ok(Number.isFinite(h[0][key]), key);
    }
    console.log(version, rapid ? 'rapid' : 'normal', pairs.length,
      Object.fromEntries(fields.map(k => [k, avg(a => a[k])])),
      {afterBright: avg(a => a.scan - a.read), afterFull: avg(a => a.scan - a.full),
       glove: mean(gloves.map(h => h[0].ms)), equipped: avg((a, b) => b.ms),
       cpu: mean(group.map(r => r.cpu))});
  }
}
