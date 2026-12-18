const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');

const root = process.argv[2] || path.join(__dirname,'../baselines');
function rows(file) {
    return fs.readFileSync(path.join(root,file),'utf8').trim().split(/\r?\n/).map(JSON.parse);
}
function percentile(a,p) {return a.slice().sort((x,y)=>x-y)[Math.ceil(a.length*p)-1];}
function mean(a) {return a.reduce((x,y)=>x+y,0)/a.length;}
function summary(a) {return [mean(a),percentile(a,.5),percentile(a,.95)].map(x=>x.toFixed(3)).join('/');}
const stamps=rows('equipment-08-command-inputs.jsonl');
const blocks=stamps.flatMap(s=>s.batches);
const lines=blocks.flatMap(b=>b.rows);
assert.equal(stamps.length,21);
console.log('inputs',stamps.length,'cards',blocks.length,'batches',lines.length,'rows');
assert.equal(new Set(blocks.map(b=>b.hash)).size,blocks.length);
for(const i of [0,1,2]) assert.equal(new Set(lines.map(r=>r[i])).size,lines.length);
const affected = [];
for(const s of stamps) {
    assert.equal(s.keep+s.removed.length,s.before);
    if(s.removed.length) affected.push(s.id);
    for(const [x,y,w,h,val] of s.removed) {
        assert.ok(y>=s.level[1]+2*s.level[3] && x+w<=s.width*2/5);
        assert.ok(/^(卸除装备|取消标记|标记为收藏|口|山|[a-zA-Z+]+山?链接)$/.test(val));
    }
}
console.log('original',stamps.reduce((n,s)=>n+s.before,0),'retained',stamps.reduce((n,s)=>n+s.keep,0),'affected',affected);
assert.deepEqual(affected,[7,8,11,17,18,19]);

const data=rows('equipment-08-commands.jsonl');
assert.equal(data.length,7*6*4);
for (const [i,row] of data.entries()){
    assert.equal(row.r,Math.floor(i/24));
    assert.equal(row.i,affected[Math.floor(i/4)%6]);
    assert.equal(row.mode,(row.r%2===0?'ABBA':'BAAB')[i%4]);
    const card=stamps[row.i];
    assert.equal(card.hash[row.mode],row.hash);
    assert.equal(row.lines,row.mode==='A'?card.before:card.keep);
}
const hot = data.filter(r=>r.r>0);
for (const id of ['all',...affected]) {
    for(const m of ['A','B']){
        const t=hot.filter(r=>r.mode===m&&(id==='all'||r.i===id));
        console.log(id,m,t.length,'detect',summary(t.map(x=>x.detect)),'recognize',summary(t.map(x=>x.recognize)),
            'ocr',summary(t.map(x=>x.ms)),'cpu',mean(t.map(x=>x.cpu)).toFixed(3));
    }
}
let model=0,total=0;
for(let i=0;i<hot.length;i+=4) {
    const g=hot.slice(i,i+4);
    const diff=k=>g.reduce((n,r)=>n+(r.mode==='B'?r[k]:-r[k]),0);
    if(diff('recognize')<0) model++;
    if(diff('ms')<0) total++;
}
console.log('winning quartets',model,total,'of',hot.length/4);

const all=rows('equipment-08-commands-all.jsonl');
assert.equal(all.length,3*21*4);
for (const [i,row] of all.entries()){
    assert.equal(row.r,Math.floor(i/84));
    assert.equal(row.i,Math.floor(i/4)%21);
    assert.equal(row.mode,(row.r%2===0?'ABBA':'BAAB')[i%4]);
    const card=stamps[row.i];
    assert.equal(card.hash[row.mode],row.hash);
    assert.equal(row.lines,row.mode==='A'?card.before:card.keep);
}
for (const [title,ids] of [['all21',stamps.map(s=>s.id)],['withControls',affected],['rest',stamps.map(s=>s.id).filter(i=>!affected.includes(i))]]) {
    for (const m of ['A','B']) {
        const t=all.filter(r=>r.r>0&&r.mode===m&&ids.includes(r.i));
        console.log(title,m,t.length,'detect',summary(t.map(x=>x.detect)),'recognize',summary(t.map(x=>x.recognize)),
            'ocr',summary(t.map(x=>x.ms)),'cpu',mean(t.map(x=>x.cpu)).toFixed(3));
    }
}
