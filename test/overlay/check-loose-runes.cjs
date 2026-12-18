// The public session projection includes rune IDs in original socket order.
const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");
const {join} = require("node:path");
const {createHash} = require("node:crypto");
const rows = readFileSync(join(__dirname,"../baselines/gear-09-source.jsonl"),"utf8")
    .trim().split(/\r?\n/).map(JSON.parse);
assert.equal(rows.length,55);
const moni = 2063887, yax = 1969054, tzic = 2093514;
const pairs = r => r.gear.filter(g => g[1] === "rune");
const count = id => rows.flatMap(pairs).flatMap(g => g.slice(2)).filter(n => n === id).length;
assert.deepEqual([moni,yax,tzic].map(count),[12,0,6]);
const selected = (id,n) => pairs(rows.find(r => r.id === id && r.number === n));
assert.deepEqual(selected("25BM",5).find(g => g[0] === 12),[12,"rune",moni,2043182]);
assert(!selected("25BM",6).some(r => r.includes(moni)));
assert.deepEqual(selected("25At",4).find(g => g[0] === 3),[3,"rune",moni,tzic]);
const images = {
    "eternal-moni-rails.png":"4ccd300085580d46bc6c8152ff5e67192da6e9ac02f84ac48b5bc9c140254f61",
    "eternal-moni.png":"77ab5030c52414d250d058f880c647a475d437142cd5eb12f7a71a333daa8760",
    "eternal-sockets.png":"d833f02e580f3be43381dd9e4788009b6618e0e6cc3243b8088a9672c9c90879",
    "eternal-tzic.png":"d3ebf192b2f7f8dd6ec21ac138cf5e9ff2873cb49690feee1f9d4cf9d22b39ec",
    "eternal-yax.png":"038c3bc5619d46d5cb42e72e59ee8bef2f287efaf480606f0949f94af3651711",
};
if (process.argv[2]) for (const [file,hash] of Object.entries(images)) {
    const bytes = readFileSync(join(process.argv[2],file));
    assert.equal(createHash("sha256").update(bytes).digest("hex"),hash,file);
}
console.log("55 selections / Moni 12 / Yax 0 / Tzic 6",process.argv[2] ? "/ 5 matching WGC files" : "");

// Live submissions, separate from the static WGC replays above.
function trace(stage) {
    return readFileSync(join(__dirname, "../baselines/equipment-09-moni-" + stage + ".jsonl"), "utf8")
        .trim().split(/\r?\n/).map(JSON.parse);
}
const before = trace("before"), after = trace("after");
for (const x of [2091,2096]) {
    const miss = before.find(e => e.event === "hover_end" && e.point[0] === x);
    assert(miss.samples >= 30 && !miss.detected && !miss.presented.some(Boolean));
}
const submitted = after.filter(e => e.event === "present");
assert.deepEqual(submitted.map(e => [e.slot, e.rows]), [
    ["仪祭符文",2], ["仪祭符文",0], ["仪祭符文",2], ["裤子",4],
]);
for (const e of [submitted[0],submitted[2]]) {
    assert.deepEqual(e.row_centers, [781.5,917.5]);
    const job = after.find(d => d.event === "scan_done" && d.scan === e.scan);
    assert.deepEqual(job.crop,[1498,667,390,340]);
}
assert.equal(submitted[3].socket_marks.length,1);
assert.equal(after.filter(e => e.event === "single_detail" && !e.overlap).length,2);
assert.equal(after.filter(e => e.event === "hidden").length,4);
console.log("Live Moni: 2 prior misses, 2 submissions; Yax unmarked, 2 clear panels");
