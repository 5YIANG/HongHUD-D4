// 08. Same cells and Y truth as check-equipment-baseline.cjs, role order focus then equipped.
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const {extract,check,movements}=require('./check-equipment-browse.cjs');

const truth=[
    {point:[2246,1231],cards:[]},
    {point:[2018,1013],cards:[[0,'胸甲',1425,[]],[1,'胸甲',877,[679,714]]]},
    {point:[1722,1011],cards:[[0,'胸甲',1140,[402]],[1,'胸甲',596,[362,398]]]},
    {point:[1945,1018],cards:[[0,'胸甲',1350,[523,587]],[1,'胸甲',810,[483,519]]]},
    {point:[2246,1231],hidden:true,cards:[]}
];
const split=[
    {point:[1,2],start:5,duration:120,cards:[],rail:[],submitted:[]},
    {point:[1,2],start:155,duration:900,cards:[[0]],rail:[],submitted:[{ms:360,frame:120,dispatch:125}]}
];
assert.equal(movements({groups:split}).groups[0].submitted[0].ms,510);
assert.throws(()=>movements({groups:[{...split[0],start:undefined},split[1]]}));
assert.throws(()=>movements({groups:[{...split[0],cards:[[0]]},split[1]]}));

for (const run of [3,4]) {
    const path=join(__dirname,'../baselines/equipment-08-f8-smith-'+run+'.jsonl');
    const events=readFileSync(path,'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const data=movements(extract(events));
    const result=check(data,truth);
    assert.deepEqual(result.errors,[]);
    assert.equal(data.scans,6);
    assert.deepEqual([result.rows,result.negatives,result.ready],[9,1,5]);
    assert(data.groups.slice(1,4).every(g=>g.duration>=1200));
    for (const e of events.filter(e=>e.event==='present')) assert.deepEqual(e.power,[850,900]);
    const panels=events.filter(e=>e.event==='comparison');
    assert.equal(panels.length,1);
    const [{panel:[x,y,w,h],overlap,changes}]=panels;
    assert.equal(overlap,false);
    assert(x>=0 && x+w<=2560 && y>250 && y+h<=1260 && (x+w<243 || x>690));
    assert.deepEqual(changes.slice(1),run===3?
        ['持平  怒气回复','增加 1197  生命上限','减少 277  点全元素抗性']:
        ['减少 3  怒气回复','减少 277  点全元素抗性']);
    const cold=data.groups[1].submitted.find(s=>s.side===1).ms;
    const warm=data.groups.slice(2,4).flatMap(g=>g.submitted.map(s=>s.ms)).sort((a,b)=>a-b);
    console.log({run,segments:data.groups.map(g=>g.segments),cold,warm,
        over300:warm.filter(v=>v>300).length,withinBudget:cold<=643.346 && warm[3]<=525.923,
        faster:warm[3]<502.952,panel:panels[0].panel});
}
