// 08, row C. This checks the captured defect only. It has no access to
// missing pixels, which are exercised with the independent Rust replay.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { join } = require('node:path');
const path = process.argv[2] || join(__dirname,'../baselines/equipment-08-row-c.jsonl');
const rows = fs.readFileSync(path,'utf8').trim().split(/\r?\n/).map(JSON.parse);
const get = (event,scan) => rows.find(r => r.event === event && r.scan === scan);
const finish = get('scan_done',27);
const final = get('present',29);
const hover = rows.slice(rows.indexOf(final)+1).find(row=>row.event==='hover_end');
assert.deepEqual(hover.point,[1945,1015]);
assert.equal(finish.result,'cancelled');
assert.equal(finish.current_generation,false);
assert.equal(finish.changed,false);
assert(!get('present',27));
assert.deepEqual(finish.crop,get('scan_done',29).crop);
assert.equal(get('present',28).card,1);
assert.equal(final.card,0);
assert.deepEqual(final.row_centers,[523,587.5]);
assert(final.readable_ms <= get('scan',27).hover_ms);
let first = hover.initial;
if (!first) {
    first = final.scanner_frames.map(f=>[f.started_ms,f.located?.[0]??null,
        f.equipped?.[0]??null,f.candidate_since_ms]);
}
const before = first.filter(r=>r[0]<get('scan',27).hover_ms).at(-1);
const miss = first.find(r=>r[0]>before[0]);
const restored = first.find(r=>r[0]>miss[0]);
assert.deepEqual(before.slice(1,3),[1353,806]);
assert.deepEqual(miss.slice(1,3),[810,null]);
assert.deepEqual(restored.slice(1,3),[1353,806]);
assert(miss[0]<finish.ready_ms && finish.ready_ms<restored[0]);
assert.equal(miss[3],miss[0]);
assert.equal(restored[3],restored[0]);
console.log({before,miss,restored,cancelled:finish.ocr_ms,equipped:get('present',28).ms,
    focus:final.ms,readToSubmit:+(final.ms-final.readable_ms).toFixed(3)});
