// Independent annotations of the 25BM mouse session, measured at 2560 x 1440.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const layouts = {
  General: {562:[1867,548],755:[1726,856],758:[2185,1077],771:[1756,690]},
  Whispers: {551:[2089,1090],560:[2389,913],562:[2289,481],692:[2389,584],
             712:[2170,584],734:[2239,752],736:[2164,913]},
  Undercity: {549:[2089,1090],551:[2089,865],560:[1790,753],562:[1989,529],563:[2189,529],
              688:[2289,640],690:[2389,753],692:[1890,640],705:[2289,865],712:[2090,641]},
};
const expected = {
  G:'562=1 755 758 771=1', Z:'562=1 755=0 758 771=1',
  W:'551 560 562 692 712 734 736', L:'560 562 692 712L 734 736',
  U:'560 562 563=1 688=1 690 692 705',
  V:'549 551 560 562 563=1 692 712', H:'549=0 551 562 563=1 712', D:'549 551 562 563=1 712',
};
function decode(e) {
  if(e.event==='hide') return '-';
  if(e.event==='press') return '+';
  assert.equal(e.event,'present');
  for(const time of [e.grab,e.untilDraw,e.draw]) assert(Number.isSafeInteger(time) && time>=0);
  if(!e.branch) {
    assert(!e.nodes.length && !e.located && !e.planned);
    return '?';
  }
  const key=e.branch.replace(/^Warplans_/,'');
  const layout=layouts[key];
  assert(layout);
  assert.equal(e.available,0);
  assert.equal(e.level, {General:3, Whispers:1, Undercity:2}[key]);
  if(key==='General' && [4,5].includes(e.variant)) {
    assert(!e.nodes.length && !e.planned && !e.located);
    return String(e.variant);
  }
  assert(e.planned && e.located);
  const actual = [...e.nodes].sort(([a],[b])=>a-b).map(([id,x,y,rank,goal,lock])=>{
    const [u,v]=layout[id];
    assert(Math.abs(x-u)<=4 && Math.abs(y-v)<=4,JSON.stringify({id,x,y,u,v}));
    assert.equal(goal,key==='General' && id!==771?3:1);
    assert(lock===true || lock===null);
    return String(id) + (rank===null?'':'='+rank) + (lock?'L':'');
  }).join(' ');
  const code=Object.keys(expected).find(k=>expected[k]===actual);
  assert(code, actual);
  assert.equal(e.variant,'VHD'.includes(code)?5:2);
  assert.equal(key,'GZ'.includes(code)?'General':'WL'.includes(code)?'Whispers':'Undercity');
  return code;
}
function report(name, sequence) {
  const events=fs.readFileSync(path.join(__dirname,'../baselines/warplan-'+name+'.jsonl'),'utf8')
    .trim().split(/\r?\n/).map(line=>JSON.parse(line));
  const codes=events.map(decode);
  assert.equal(codes.join(''),sequence);
  const changes=[], shown=[];
  for(const [i,e] of events.entries()){
    if(i) assert(e.us > events[i-1].us);
    if(e.event==='press') {
      const ahead=events.slice(i+1);
      const gone=ahead.find(x=>x.event==='hide'||!x.nodes?.length);
      const old=events[i-1].branch;
      const next=ahead.find(x=>x.event==='present'&&x.branch&&x.branch!==old&&x.us-e.us<1000000);
      changes.push({clearMs:(gone.us-e.us)/1000,next:next?.branch,ms:next?(next.us-e.us)/1000:null});
    }
    if(e.nodes?.length) shown.push((e.grab+e.untilDraw+e.draw)/1000);
  }
  const times=shown.slice(1).sort((a,b)=>a-b);
  const rank=p=>times[Math.ceil(times.length*p)-1];
  console.log({name, changes, cold:shown[0], hot:times.length,p50:rank(.5),p95:rank(.95),max:times.at(-1),
    over300:shown.filter(ms=>ms>300).length});
}
report('initial','G-5-4-GZ+G?WWWL+W?UUU-V-VVH+D-5+?V-V');
report('final','U+-GZ+-WL+-U+-');
for (const [run, windows] of Object.entries(require('../baselines/warplan-steady.json'))) {
  const total=k=>windows.reduce((sum,w)=>sum+w[k],0);
  assert(windows.length && windows.every(w=>w.ms>=4900 && w.probes>0 && w.reads>0));
  console.log({run,windows:windows.length,hz:1000*total('reads')/total('ms'),
    maxProbeWindowP95us:Math.max(...windows.map(w=>w.p95))});
}
