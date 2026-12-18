// Check the labelled 25BM-5 row, two revisits and an actual move + sort.
// Never merge a new foreground session into an already submitted hover.
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { check, extract } = require('./check-equipment-browse.cjs');
const truth = structuredClone(require('../baselines/equipment-08-browse.json'));
truth[11].cards[0][3].push(568,599); // set name and threshold bonus
const events = readFileSync(join(__dirname,'../baselines/equipment-08-sorted.jsonl'),'utf8')
    .trim().split(/\r?\n/).map(JSON.parse);
const data = extract(events);
assert.deepEqual(data.errors, []);
const blank = (point,hidden=false)=>({point,cards:[],hidden});
const emptySlot = [2246,1231], sort = [1670,926];
const checks = (offset,labels) => {
    const groups = data.groups.slice(offset,offset+labels.length);
    const result = check({groups,errors:[]},labels);
    assert.deepEqual(result.errors, []);
    return result;
};
const browse = checks(0,truth);
// The game lost foreground while the pointer stayed on the helmet.
// Seven successful reconfirmations and two interrupted attempts.
const helmet = {...truth[16],hidden:false};
const restarts = checks(17,Array.from({length:9},(_,i)=>
    [5,7].includes(i) ? blank(helmet.point) : helmet));
assert(data.groups[28].duration < 100); // traversed hammer
const transitions = [
    blank(emptySlot,true),blank(sort),blank(truth[11].point),truth[1],
    {point:emptySlot,hidden:true,cards:[[0,'胸甲',1656,[523,588]],[1,'胸甲',1116,[483,519]]]},
    blank([2441,1206],true),{...truth[11],hidden:false},
    ...Array.from({length:10},(_,i)=>blank(truth[1].point,i===0)),
    blank(sort),truth[1],blank(emptySlot,true)
];
assert.equal(data.groups.length,26+transitions.length);
const sorted = checks(26,transitions);
const primary = data.groups.slice(0,17).concat(data.groups.slice(26));
const ready = primary.flatMap(g=>g.submitted.filter((_,i)=>g.cards[i][3].length).map(s=>s.ms));
const cold = ready.shift();
ready.sort((a,b)=>a-b);
console.log({browse,restarts,sorted,cold,hot:ready.length,over300:ready.filter(x=>x>300).length,
    p50:ready[Math.ceil(ready.length*.5)-1],p95:ready[Math.ceil(ready.length*.95)-1],max:ready.at(-1)});
