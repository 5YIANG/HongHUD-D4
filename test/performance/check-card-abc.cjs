// Recompute nearest-rank percentiles from the anonymized live runs.
const assert = require('node:assert/strict');
const runs = process.argv[2]
  ? JSON.parse(require('node:fs').readFileSync(process.argv[2], 'utf8'))
  : require('../baselines/card-abc-20261219.json');
const sequence = runs.map(r=>r.label[0]).join('');
const unified = ['PNNPNPPNNPPNPNNP','PNNPNPPNPNNPNPPN'].includes(sequence);
if (!unified) assert.equal(sequence, 'ABCCBABCAACB');
function quantile(values, p) {
  const sorted = [...values].sort((a,b)=>a-b);
  return sorted[Math.ceil(sorted.length*p)-1];
}
const mean = a => +(a.reduce((sum,x)=>sum+x,0)/a.length).toFixed(2);
for (const mode of (unified ? 'PN' : 'ABC')) {
  const selected = runs.filter(r=>r.label[0]===mode);
  for (const r of selected) {
    if (unified) {
      assert.equal(r.ocrMs.length,2);
      assert.ok(r.grabMs.length && r.grabMs.every(t=>Number.isFinite(t) && t>=0));
      assert.ok(r.focusMs>0 && r.bothMs>=r.focusMs);
      assert.equal(r.gameIntervals100ns.length>0, sequence==='PNNPNPPNPNNPNPPN');
    }
    assert.equal(r.drawUs.length,42);
    assert.ok(r.gameIntervals100ns.every(t=>Number.isInteger(t)&&t>0));
    assert.ok(r.drawUs.every(t=>Number.isInteger(t)&&t>0));
    assert.ok(r.singleOnly.every(i=>i>=0 && i<42));
  }
  const draw = selected.flatMap(r=>r.drawUs.filter((_,i)=>!r.singleOnly.includes(i)));
  const all = selected.flatMap(r=>r.drawUs);
  const game = selected.flatMap(r=>r.gameIntervals100ns);
  const display = selected.flatMap(r=>r.displayIntervals100ns ?? []);
  const fps = ticks => ticks.length
    ? +(ticks.length*1e7/ticks.reduce((sum,t)=>sum+t,0)).toFixed(2) : null;
  if (display.length) {
    for (const r of selected) {
      assert.ok(r.gameIntervals100ns.length > 0);
      assert.equal(r.displayIntervals100ns.length,r.gameIntervals100ns.length);
      assert.ok(r.displayIntervals100ns.every(t=>Number.isInteger(t)&&t>0));
    }
  }
  const pct = (values, divisor) => [.50,.95,.99].map(p=>quantile(values,p)/divisor);
  console.log(mode, {
    paired: draw.length, drawMs: pct(draw,1000), allMs: pct(all,1000),
    intervals: game.length, gameMs: game.length ? pct(game,10000) : null,
    submitFps: fps(game),
    ...(display.length ? {
      displayFps: fps(display), displayMs: pct(display,10000),
      ...(!unified ? {ocrMs: mean(selected.flatMap(r=>r.ocrMs))} : {})
    } : {}),
    over33ms: game.length ? game.filter(t=>t>1e7/30).length : null,
    ...(selected.every(r=>Number.isFinite(r.privateMiB)) ? {
      privateMiB: mean(selected.map(r=>r.privateMiB)),
      peakRssMiB: mean(selected.map(r=>r.peakMiB)),
      dropped: game.length ? selected.reduce((sum,r)=>sum+r.dropped,0) : null
    } : {}),
    ...(unified ? {
      grabMs: pct(selected.flatMap(r=>r.grabMs),1),
      ocrMs: mean(selected.flatMap(r=>r.ocrMs)),
      ocrP95: quantile(selected.flatMap(r=>r.ocrMs), .95),
      focusMs: mean(selected.map(r=>r.focusMs)),
      bothMs: mean(selected.map(r=>r.bothMs))
    } : {}),
    coldDrawMs: mean(selected.map(r=>r.firstDrawUs/1000)),
    firstCardMs: mean(selected.map(r=>r.cardMs)),
    overlayCpuMs: mean(selected.map(r=>r.cpuMs)), rssMiB: mean(selected.map(r=>r.rssMiB))
  });
}
