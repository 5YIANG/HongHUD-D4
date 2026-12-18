// Extract only primary-chain game present intervals and aggregate load samples.
// Input is the local PresentMon v1 --qpc_time CSV and the accompanying PS logs.
const assert = require('node:assert/strict');
const {readFileSync} = require('node:fs');
const {join} = require('node:path');
const reference = join(__dirname, '../baselines/equipment-present.json');
const hz = 10_000_000;
// The first take includes recovery from the background frame cap. Preserve
// its short [4,8) observation separately. The repeat uses [0,10) throughout.
const phases = ['off5','on5','off6','on6','off7','on7','off8','on8'];
const round = n => +n.toFixed(4);
function extract(dir,repeat) {
    // These particular exports have neither embedded commas nor embedded newlines.
    function rows(file) {
        const parse = line => line.split(',').map(c=>c.replace(/^"|"$/g,''));
        const [header,...values] = readFileSync(join(dir,file),'utf8').trim().split(/\r?\n/).map(parse);
        return values.map(values=>{
            assert.equal(values.length,header.length);
            return Object.fromEntries(header.map((h,i)=>[h,values[i]]));
        });
    }
    const all = rows(repeat?'game2.csv':'game.csv');
    assert.equal(new Set(all.map(r=>r.ProcessID)).size,1);
    assert(all.every(r=>r.Application==='Diablo IV.exe'));
    const chains = new Map();
    for (const r of all) {
        const key = r.SwapChainAddress;
        if (!chains.has(key)) chains.set(key,[]);
        chains.get(key).push(r);
    }
    const primary = [...chains.values()].sort((a,b)=>b.length-a.length)[0];
    const windows = rows(repeat?'repeat-windows.csv':'frames-windows.csv');
    const duration = repeat ? 10 : 4;
    const settle = repeat ? 0 : 4;
    const data = {};
    for (const phase of repeat ? phases.slice(4) : phases.slice(0,4)) {
        const [start,end] = windows.filter(r=>r.phase===phase);
        assert(start.edge==='begin' && end.edge==='end');
        const lo = +start.qpc + settle*hz;
        const hi = lo + hz*duration;
        assert(hi<=+end.qpc);
        const load = rows('cpu-'+phase+'.csv').filter(r=>Number(r.t)>settle && Number(r.t)<=settle+duration).map(r=>[
            round(+r['Diablo IV']), r['HongHUD-Overlay'] ? round(+r['HongHUD-Overlay']) : null,
            +r.gpu,+r.vram
        ]);
        data[phase] = {load};
        if (lo<+primary[0].QPCTime || hi>+primary.at(-1).QPCTime) continue;
        const ticks = [], dropped = [];
        for (let i=1;i<primary.length;i++) {
            const r = primary[i], prior = +primary[i-1].QPCTime;
            if (prior<lo || +r.QPCTime>hi) continue;
            const delta = Math.round(r.msBetweenPresents*(hz/1000));
            assert.equal(delta,+r.QPCTime-prior);
            if (+r.Dropped) dropped.push(ticks.length);
            ticks.push(delta);
        }
        Object.assign(data[phase],{ticks,dropped});
    }
    return data;
}
function check(data) {
    const mean = vals=>round(vals.reduce((a,b)=>a+b,0)/vals.length);
    for (const phase of phases) {
        const duration = +phase.at(-1)>=7 ? 10 : 4;
        const {load,ticks,dropped} = data[phase];
        assert(load.length>=duration*1.5);
        for (const [game,hud,gpu,vram] of load) {
            assert(game>0 && game<=100 && gpu>=0 && gpu<=100 && vram>0);
            assert(phase.startsWith('on') ? hud>0 && hud<=100 : hud===null);
        }
        const m = {samples:load.length, game:mean(load.map(r=>r[0])),
            hud:phase.startsWith('on')?mean(load.map(r=>r[1])):null,
            gpu:mean(load.map(r=>r[2])),peak:Math.max(...load.map(r=>r[3]))};
        if (!phase.endsWith('6')) {
            assert(ticks.every(n=>Number.isSafeInteger(n) && n>0));
            assert(dropped.every(i=>Number.isInteger(i) && i>=0 && i<ticks.length));
            const seconds = ticks.reduce((a,b)=>a+b,0)/hz;
            assert(seconds>duration-.1 && seconds<=duration);
            const ms = ticks.map(n=>n/(hz/1000)).sort((a,b)=>a-b);
            const rank = p=>ms[Math.ceil(ms.length*p)-1];
            Object.assign(m,{n:ms.length,dropped:dropped.length,p50:rank(.5),
                p95:rank(.95),p99:rank(.99),max:ms.at(-1)});
        } else assert.equal(ticks,undefined);
        console.error(phase,JSON.stringify(m));
    }
}
const data = process.argv[2] ? {...extract(process.argv[2],false),...extract(process.argv[2],true)}
    : JSON.parse(readFileSync(reference,'utf8'));
check(data);
if (process.argv[2]) console.log(JSON.stringify(data));
