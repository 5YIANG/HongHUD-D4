// A = ccd36df, H = confirmed focused-card reuse. No title trace in A.
const assert = require('node:assert/strict')
const runs = require('../baselines/equipment-repeat-live-20261219.json')
const items = {
  1796: ['苦涩指环', 900, 1256, null, 850, 809],
  2091: ['凶恶印戒', 850, 1549, null, 850, 718],
  2243: ['沉默皮肤', 850, 1695, null, 850, 649],
  2462: ['角斗士的重任', 850, 1915, 583, 836, 584],
}
assert.equal(runs.map(r => r.version).join(''), 'AHHAHAAHHAAH')
for (const [i, run] of runs.entries()) {
  const quick = i >= 8
  const pair = i < 4 || quick ? [1796, 2091] : [2243, 2462]
  // rush2 opened late and recorded only the final four moves.
  assert.equal(run.hovers.length, run.name === 'rush2' ? 4 : 6)
  for (const [j, hover] of run.hovers.entries()) {
    assert.equal(hover.x, pair[j % 2])
    const [title, power, header, row, equipped, otherRow] = items[hover.x]
    const focus = hover[0], other = hover[1]
    const remaining = run.hovers.length - j
    if (quick && remaining >= 2 && remaining <= 4) {
      assert.ok(!focus && !other)
      continue
    }
    if (run.version === 'H') assert.equal(focus.title, title)
    else assert.equal(focus.reused, false)
    assert.equal(other.reused, false)
    assert.ok(Math.abs(focus.header - header) <= 2)
    for (const [card, p, y] of [[focus, power, row], [other, equipped, otherRow]]) {
      assert.equal(card.issue, null)
      assert.equal(card.power, p)
      assert.equal(card.y.length, y === null ? 0 : 1)
      if (y !== null) assert.ok(Math.abs(card.y[0] - y) <= 2)
    }
  }
}

const mean = (xs, f) => +(xs.reduce((n, x) => n + f(x), 0) / xs.length).toFixed(2)
for (const [group, series] of [['rings', runs.slice(0, 4)], ['armor', runs.slice(4, 8)], ['all', runs.slice(0, 8)]]) {
  for (const version of ['A', 'H']) {
    const arm = series.filter(r => r.version === version)
    const repeats = arm.flatMap(r => r.hovers.slice(2))
    console.log(group, version, {
      count: repeats.length, hits: repeats.filter(h => h[0].reused).length,
      focusMs: mean(repeats, h => h[0].ms), equippedMs: mean(repeats, h => h[1].ms),
      afterBrightMs: mean(repeats, h => h[0].ms - h[0].full),
      cpuPercent: mean(arm, r => r.cpu), workingSetMiB: mean(arm, r => r.rss),
    })
  }
}
