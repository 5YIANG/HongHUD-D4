const {test} = require('node:test');
const assert = require('node:assert/strict');
const {extract,check,movements} = require('./check-equipment-browse.cjs');

const route=[
    {point:[1992,413],cards:[[0,'手套',1402,[474,510]]],rail:true},
    {point:[1722,1011],cards:[]},
    {point:[2018,1012],cards:[[0,'胸甲',1425,[]],[1,'胸甲',877,[679,714]]]},
    {point:[2290,1228],cards:[],hidden:true},
];
function events() {
    const hover=i=>({event:'hover',point:route[i].point});
    const end=(i,ms,scanner_frames=[])=>({event:'hover_end',point:route[i].point,ms,
        presented:[0,1].map(j=>route[i].cards.some(c=>c[0]===j)),scanner_frames});
    const send=scan=>({event:'scan',scan,frame_ms:75,hover_ms:80});
    const done=(scan,card,x,current=true)=>({event:'scan_done',scan,card,crop:[x,78,533,1065],
        current_generation:current,changed:current,result:'view'});
    const show=(scan,card,slot,row_centers,ms)=>({event:'present',scan,card,slot,
        rows:row_centers.length,row_centers,ms});
    // Historical 02-gloves geometry. Durations and other events are simulated.
    const frames=[ [218,[1395,180,540,952]], [249,[1402,78,533,1065]], [349,[1402,146,533,881]],
        [410,[1402,78,533,1065]] ].map(([started_ms,located])=>({started_ms,located,candidate_since_ms:218}));
    return [
        hover(0),send(1),done(1,0,1402),show(1,0,'手套',[474,509.5],496),end(0,1350,frames),
        hover(1),{event:'hidden'},send(2),end(1,92),
        hover(2),done(2,0,1140,false),send(3),send(4),done(3,0,1425),show(3,0,'胸甲',[],311),
        done(4,1,877),show(4,1,'胸甲',[679,714],403),end(2,1420),
        hover(3),{event:'hidden'},end(3,1300),
    ];
}
test('in-flight switch, changed glove border, confirmed zero and independent peer',()=>{
    const data=extract(events());
    const result=check(data,route);
    assert.deepEqual(result.errors,[]);
    assert.equal(data.discarded,1);
    assert.equal(result.ready,2);
    assert.equal(result.negatives,1);
    assert.equal(result.rows,4);
    assert.equal(result.p95,496);
});
for(const [name,corrupt] of Object.entries({
    'missed visible row': e=>{e[16].row_centers.pop();e[16].rows--;},
    'wrong comparison crop': e=>e[15].crop[0]=1425,
    'wrong card role': e=>e[16].card=0,
    'applied stale generation': e=>e[10].changed=true,
    'applied previous hover': e=>{e[10].current_generation=true;e[10].changed=true;},
    'wrong label': e=>e[3].slot='胸甲',
    'old rows after switch': e=>{e[14].row_centers=[474,510];e[14].rows=2;},
    'candidate reset': e=>e[4].scanner_frames[3].candidate_since_ms=410,
    'duplicate submission': e=>e.splice(4,0,e[3]),
    'flicker': e=>e.splice(4,0,{event:'hidden'}),
    'missing withdrawal': e=>e.splice(19,1),
    'no zero-row diagnosis': e=>e.splice(14,1),
    'late submission': e=>e[16].ms=1201,
    'truncated file': e=>e.pop(),
})) {
    test('reject '+name,()=>{
        const records=events();
        corrupt(records);
        assert(check(extract(records),route).errors.length>0);
    });
}

test('the initial 25BM run exposed two overlong aspect blocks', () => {
    const truth = require('../baselines/equipment-08-browse.json');
    const log = require('node:fs').readFileSync(require('node:path').join(__dirname,
        '../baselines/equipment-08-browse-initial.jsonl'), 'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const data = extract(log);
    assert.deepEqual(data.errors, []);
    assert.equal(data.scans, 28);
    const result = check(data,truth);
    assert.deepEqual(result.errors, ['13  wrong rows on side 1','17  wrong rows on side 0']);
    assert.deepEqual([result.positives,result.negatives,result.rows,result.missed,result.extras,result.timeouts],
        [23,5,49,0,12,0]);
    for (const [i,j] of [[12,1],[16,0]]) {
        const line = data.groups[i].cards[j];
        assert.equal(line[3].length - truth[i].cards[j][3].length, 6);
    }
    const comparisons = log.filter(e=>e.event==='comparison');
    assert(comparisons.every(e=>!e.overlap));
    assert.deepEqual(comparisons.map(e=>e.changes.slice(1)),
        [['持平  怒气回复'],['增加 85  武器伤害','减少 2  点力量']]);
    assert.deepEqual(log.filter(e=>e.event==='present').map(e=>e.power), [
        850,850,850,850,850,850,850,762,850,814,850,670,850,850,850,762,850,850,
        850,850,850,789,850,850,850,850,836,789
    ].map(actual=>[actual,900]));
});

// Truth from 25BM/5 WGC captures and affix/sockets.rs. This short
// dispatch sequence is synthetic; the live gem case below uses actual logs.
const season = require('../baselines/equipment-08-sockets.json');
const helmet = [season[1],season[2],season.at(-1)];
function helmTrace() {
    const log=[];
    let scan=0;
    function show(card,x,actual,row_centers,anchors,ms) {
        ++scan;
        const names=['Pair','Condition','Condition','Effect','Effect','Overflow'];
        const socket_marks=anchors.map((y,i)=>['Rune('+names[i]+')',x+36,y-13,4,26]);
        log.push(
            {event:'scan',scan,frame_ms:235,hover_ms:239,scanner:{ready:card?'stable':'fade'}},
            {event:'scan_done',scan,card,crop:[x,70,533,1032],current_generation:true,changed:true,result:'view'},
            {event:'present',scan,card,ms,header_x:x+45,slot:'头盔',power:[actual,900],
                rows:row_centers.length,row_centers,socket_marks,readable_ms:181});
    }
    log.push({event:'hover',point:[1871,1015],start_ms:20});
    show(0,1291,850,[326,426.5],[],298);
    show(1,748,789,[149,468,500,531.5,326],[564,598,629,658,689,718],448);
    log.push({event:'hover_end',point:[1871,1015],ms:1500,presented:[true,true],scanner_frames:[]},
        {event:'hover',point:[1993,159],start_ms:1540},{event:'hidden'});
    show(0,1402,789,[203,523,554,584,380],[618,652,682,712,743,772],346);
    log.push({event:'hover_end',point:[1993,159],ms:1500,presented:[true,false],scanner_frames:[]},
        {event:'hover',point:[2441,1206],start_ms:3060},{event:'hidden'},
        {event:'hover_end',point:[2441,1206],ms:1500,presented:[false,false],scanner_frames:[]});
    return log;
}

test('double to single: same 789 helm, six independent rune marks each time',()=>{
    const result=check(extract(helmTrace()),helmet);
    assert.deepEqual(result.errors,[]);
    assert.equal(result.rows,12);
    assert.deepEqual(result.sockets,{sides:3,zeros:1,unknown:0,unscored:0,expected:12,rows:12,missed:0,extras:0});
    assert.deepEqual(result.focus.submit,{n:2,p50:298,p95:346,over300:1});
    assert.deepEqual(result.equipped.submit,{n:1,p50:448,p95:448,over300:1});
    assert.equal(result.focus.readToSubmit.p95,165);
    assert.equal(result.equipped.readToSubmit.p95,267);
    assert.equal(result.focus.fade,2);
});
for(const [name,corrupt] of Object.entries({
    'wrong power on the same slot': ([,v])=>v.power[0]=850,
    'marker on the other card': ([,v])=>v.socket_marks[0][1]+=540,
    'duplicated condition and missing condition': ([,v])=>v.socket_marks[1]=v.socket_marks[2],
    'overflow lost': ([,v])=>v.socket_marks.pop(),
    'same count but shifted': ([,v])=>v.socket_marks[5][2]+=16,
    'missing kind': ([,v])=>v.socket_marks[5][0]='Rune(Effect)',
    'old six marks after translation': ([,v,w])=>w.socket_marks=v.socket_marks,
    'old six marks on explicit zero': ([u,v])=>u.socket_marks=v.socket_marks.map(([k,x,...a])=>[k,x+543,...a]),
    'ordinary and socket claim the same row': ([,v])=>v.row_centers[0]=564,
    'socket truth cannot verify old logs': ([u])=>delete u.socket_marks,
    'malformed mark': ([,v])=>v.socket_marks[0]=null,
    'bad timestamp': ([u])=>u.readable_ms=u.ms+1,
    'stale generation': (_,e)=>e.find(v=>v.event==='scan_done'&&v.scan===2).current_generation=false,
    'missing clear on empty slot': (_,e)=>e.splice(-2,1),
    'missing clear on switch': (_,e)=>e.splice(e.findIndex(v=>v.event==='hidden'),1),
})) {
    test('reject '+name,()=>{
        const log=helmTrace();
        corrupt(log.filter(e=>e.event==='present'),log);
        assert(check(extract(log),helmet).errors.length);
    });
}

test('legacy truth stays unscored for sockets; no sockets is not inferred',()=>{
    const log=helmTrace();
    for (const e of log) delete e.socket_marks;
    const truth=structuredClone(helmet);
    for (const t of truth) for (const card of t.cards) card.pop();
    const a=check(extract(log),truth);
    assert.deepEqual(a.errors,[]);
    assert.equal(a.sockets.unscored,3);
    assert.equal(a.sockets.zeros,0);
    const b=check(extract(log),helmet);
    assert.equal(b.sockets.unknown,3);
    assert.equal(b.sockets.missed,12);
    assert.equal(b.ready,0);
});

test('wrong slot and same power: explicit empty read must not borrow another item',()=>{
    const log=helmTrace(),truth=structuredClone(helmet);
    const v=log.find(e=>e.event==='present' && e.scan===3);
    v.rows=0; v.row_centers=[]; v.readable_ms=null; v.socket_marks=[];
    truth[1].cards[0]=[0,'头盔',1400,[],{power:[789,900],sockets:[]}];
    const a=check(extract(log),truth);
    assert.deepEqual(a.errors,[]);
    assert.equal(a.sockets.zeros,2);
    assert.equal(a.focus.zero.p95,346);
    assert.equal(a.focus.submit.n,1);
    v.socket_marks=[['Rune(Effect)',1438,699,4,26]];
    const b=check(extract(log),truth);
    assert.equal(b.sockets.extras,1);
    assert.equal(b.focus.zero.n,0);
    assert(b.errors.length);
});

test('only sockets can be positive; no invented readable timestamp',()=>{
    const log=helmTrace(),truth=structuredClone(helmet);
    const v=log.find(e=>e.event==='present' && e.scan===3);
    v.rows=0; v.row_centers=[]; v.readable_ms=null;
    truth[1].cards[0][3]=[];
    const result=check(extract(log),truth);
    assert.deepEqual(result.errors,[]);
    assert.equal(result.focus.submit.n,2);
    assert.equal(result.focus.readToSubmit.n,1);
});

test('rejoining an interrupted stationary hover also shifts first readable time',()=>{
    const log=helmTrace();
    log.unshift({event:'hover',point:[1871,1015],start_ms:0},
        {event:'hover_end',point:[1871,1015],ms:15,presented:[false,false],scanner_frames:[]});
    const result=check(movements(extract(log)),helmet);
    assert.deepEqual(result.errors,[]);
    assert.equal(result.equipped.submit.p95,468);
    assert.equal(result.equipped.readToSubmit.p95,267);
});

test('actual Eternal 25BM/5 equipment hovers: only +120 has a matching gem',()=>{
    const truth=require('../baselines/equipment-09-eternal.json');
    const log=require('node:fs').readFileSync(require('node:path').join(__dirname,
        '../baselines/equipment-09-eternal.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const result=check(extract(log),truth);
    assert.deepEqual(result.errors,[]);
    assert.deepEqual([result.expected,result.rows,result.sockets.rows,result.sockets.zeros],[3,16,1,2]);
    assert.deepEqual(result.focus.submit,{n:3,p50:449.64,p95:459.827,over300:3});
    assert.equal(result.focus.readToSubmit.p95,237.646);
});

test('loose rune marks remain separate when switching back to gem equipment',()=>{
    const log=require('node:fs').readFileSync(require('node:path').join(__dirname,
        '../baselines/equipment-09-moni-after.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const truth=[
        {point:[2095,1015],cards:[[0,'仪祭符文',1498,[782,918],{sockets:[]}]]},
        {point:[2167,1012],hidden:true,cards:[[0,'仪祭符文',1572,[],{sockets:[]}]]},
        {point:[2262,1253],hidden:true,cards:[]},
        {point:[2091,1010],cards:[[0,'仪祭符文',1498,[782,918],{sockets:[]}]]},
        {point:[2211,927],hidden:true,cards:[]},
        {point:[1992,546],cards:[[0,'裤子',1402,[394,429,465,571],{power:[900,900],sockets:[['Gem',733]]}]]},
        {point:[2367,37],hidden:true,cards:[]},
    ];
    const result=check(extract(log),truth);
    assert.deepEqual(result.errors,[]);
    assert.deepEqual([result.rows,result.negatives,result.sockets.rows,result.sockets.zeros],[8,1,1,3]);
    assert.equal(result.focus.zero.p95,299.147);
    assert.equal(result.focus.submit.p95,463.589);
});

test('real seasonal single, pair and revisit score rune rows separately and fail glove resubmission',()=>{
    const truth=require('../baselines/equipment-08-sockets.json');
    const log=require('node:fs').readFileSync(require('node:path').join(__dirname,
        '../baselines/equipment-08-sockets-rail.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const result=check(extract(log),truth);
    assert.deepEqual(result.errors,['hover 4 vanished after submit','4  unexpected submit 5']);
    assert.deepEqual([result.expected,result.rows,result.extras,result.missed,result.timeouts],[10,27,2,0,0]);
    assert.deepEqual(result.sockets,{sides:10,zeros:7,unknown:0,unscored:0,expected:18,rows:18,missed:0,extras:0});
    assert.equal(result.equipped.submit.p95,580.374);
});
