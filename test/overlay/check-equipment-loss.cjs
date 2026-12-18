// Historical A/B only. B (unconditional red enhancement) failed the independent
// holdout and was rejected. loss_replay.rs measures the shipping sign retry.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");

const truth = {
  "chest-leg": ["6.8%资源消耗减免", "+277点全元素抗性"],
  "chest-rare": ["+3怒气回复", "+277点全元素抗性"],
  "set-damage": ["x28%暴击伤害增倍", "x18%全伤害增倍", "插槽(2)"],
};
const filters = ["triangle", "catmull", "lanczos", "gaussian"];
const clean = s => s.replace(/\s/g, "").replace(/^[。·•]+/, "").replace(/[×X]/g, "x");
const file = join(__dirname, "../baselines/equipment-loss-ocr.json");

// The optional input is the isolated A/B harness log. Only release the
// exact matches, indices of missed rows and timings, never raw screenshots.
function reduceLog(path) {
  const runs = new Map();
  for (const line of readFileSync(path, "utf8").replace(/^\uFEFF/, "").trim().split(/\r?\n/)) {
    const row = JSON.parse(line);
    if (!runs.has(row.id)) runs.set(row.id, []);
    const records = runs.get(row.id);
    const order = runs.size % 2 === 1 ? [0, 1, 2, 3] : [2, 3, 0, 1];
    assert.equal(row.round, order[records.length]);
    records.push(row);
  }
  return [...runs].map(([key, records]) => {
    assert.equal(records.length, 4);
    const [filter, width, card, side] = key.split(" ");
    const [a, b, b2, a2] = records.sort((x,y) => x.round - y.round);
    const outside = r => r.lines.filter(([, y, , h]) => side === "1"
      || y + h / 2 < r.band[0] || y + h / 2 > r.band[1]);
    for (const [one, two] of [[a, a2], [b, b2]]) {
      assert.deepEqual(one.lines, two.lines);
      assert.deepEqual(one.changes, two.changes);
    }
    assert.deepEqual(outside(a), outside(b));
    function misses(r) {
      if (side === "1") return [];
      const title = r.lines.findIndex(l => clean(l[4]).includes("装备时损失属性"));
      assert(title >= 0);
      const red = r.lines.slice(title + 1).filter(([, y, , h]) =>
        y + h / 2 >= r.band[0] && y + h / 2 <= r.band[1]).map(l => clean(l[4]));
      const expected = truth[card];
      const changes = r.changes.map(([,text]) => clean(text));
      assert(changes.every(t => t.startsWith("+") && expected.includes(t)));
      assert.equal(new Set(changes).size, changes.length);
      return [expected.map((t,i) => !red.includes(t) ? i : -1).filter(i => i >= 0),
        expected.map((t,i) => t.startsWith("+") && !changes.includes(t) ? i : -1).filter(i => i >= 0)];
    }
    // Durations use named A1, B1, B2, A2 order, independently of execution order.
    return [filter, Number(width), card, Number(side), misses(a), misses(b), records.map(r => Math.round(r.ms * 1000))];
  });
}

function check(data) {
  const expected = new Set();
  for (const filter of filters) for (const card of Object.keys(truth)) {
    for (const width of filter === "triangle" ? [2560,1024,1280,1440,1920] : [1024,1280,1440,1920]) {
      for (const side of [0,1]) expected.add([filter,width,card,side].join(" "));
    }
  }
  const samples = [[], []], delta = [];
  let rows = 0, candidates = 0, oldMiss = 0, oldSkipped = 0;
  for (const [filter,width,card,side,a,b,us] of data) {
    assert(expected.delete([filter,width,card,side].join(" ")));
    assert(us.length === 4 && us.every(v => Number.isSafeInteger(v) && v > 0));
    samples[0].push(us[0], us[3]);
    samples[1].push(us[1], us[2]);
    delta.push((us[1] + us[2] - us[0] - us[3]) / 2);
    if (side === 1) {
      assert.deepEqual([a,b], [[],[]]);
      continue;
    }
    assert.deepEqual(b, [[],[]]);
    assert(a[0].every(i => truth[card][i]));
    assert(a[1].every(i => truth[card][i].startsWith("+")));
    rows += truth[card].length;
    candidates += truth[card].filter(t => t.startsWith("+")).length;
    oldMiss += a[0].length;
    oldSkipped += a[1].length;
  }
  assert.equal(expected.size, 0);
  const percentile = (values, p) => (values.sort((a,b) => a-b)[Math.ceil(values.length * p) - 1] / 1000).toFixed(3);
  return { sides: data.length, red: [rows - oldMiss, rows], candidates: [candidates - oldSkipped, candidates],
    p50and95ms: samples.map(v => [percentile(v, .5), percentile(v, .95)]), pairedP50ms: percentile(delta, .5) };
}

if (process.argv[2]) {
  const data = reduceLog(process.argv[2]);
  check(data);
  process.stdout.write("[\n" + data.map(r => "  " + JSON.stringify(r)).join(",\n") + "\n]\n");
} else {
  console.log(check(JSON.parse(readFileSync(file, "utf8"))));
}
