const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const src=process.argv[2]||path.join(__dirname,'../baselines/equipment-08-footer.jsonl');
const logs=fs.readFileSync(src,'utf8').trim().split(/\r?\n/).map(JSON.parse);
const ocr=logs.filter(r=>r.read),whole=logs.filter(r=>r.pairs);
const p=(xs,k)=>xs.slice().sort((a,b)=>a-b)[Math.ceil(k*xs.length)-1];
const mean=a=>a.reduce((n,x)=>n+x,0)/a.length;
const three=a=>[mean(a),p(a,.50),p(a,.95)].map(x=>x.toFixed(3)).join('/');
assert.equal(ocr.map(r=>r.variant).join(''),'ABBABAAB');
assert.equal(whole.map(r=>r.variant).join(''),'ABBABAABBAABABBAABBABAAB');
for(const variant of ['A','B']) {
 const runs=ocr.filter(r=>r.variant===variant),pairs=[],raw=[];
 for(const r of runs){
  assert.equal(r.read.length,42);
  for(const [index,[pass,side,us,det,count,digest]] of r.read.entries()){
   assert.equal(pass,Math.floor(index/14));assert.equal(side,index%14);
   assert.ok(us>det && det>0);assert.ok(count>0);assert.match(digest,/^[0-9a-f]{16}$/);
   assert.deepEqual(r.read[index].slice(-2),runs[0].read[side].slice(-2));
   if(!pass)continue;
   raw.push(us/1000);
   if([1,3,5,10,13].includes(side))pairs.push((us+r.read[index-1][2])/1000);
  }
 }
 assert.equal(pairs.length,40);assert.equal(raw.length,112);
 const lines=runs[0].read.slice(0,14).reduce((n,t)=>n+t[4],0);
 assert.equal(lines,variant==='A'?315:280);
 console.log(variant,'OCR 40 pairs avg/P50/P95 ms',three(pairs),'112 sides',three(raw),'CPU/side',three(runs.map(r=>r.cpu_us/42000)));
 const copies=whole.filter(r=>r.variant===variant);
 for(const x of copies){
  assert.deepEqual(x.pairs.map(s=>s[0]),[20,0,55,20,0,55,20,55]);
  for(const [i,[gap,slot,focus,both,first,last,stale]] of x.pairs.entries()){
   assert.equal(slot,i%2?'胸甲':'头盔');
   assert.ok(focus>0&&focus<both&&first>0&&last>0);
   assert.equal(stale,gap?'cancelled':null);
  }
 }
 for(const phase of ['steady','interrupt']){
  const subset=copies.flatMap(r=>r.pairs).filter(r=>Boolean(r[0])===(phase==='interrupt'));
  const series=i=>three(subset.map(x=>x[i]));
  console.log(variant,phase,subset.length,'focus',series(2),'both',series(3),'equipped OCR',series(5),'>300ms',subset.filter(x=>x[3]>300).length);
 }
 console.log(variant,'process CPU ms',three(copies.map(x=>x.cpu_ms)));
}

// Full live sessions use the same independent row and socket annotations.
// The first two sides belong to a single cold hover even with OCR prewarmed.
const {extract,check}=require('./check-equipment-browse.cjs');
const row=name=>fs.readFileSync(path.join(__dirname,'../baselines/equipment-08-row'+name),'utf8');
const truth=JSON.parse(row('.json'));
for(const tag of ['a','b']){
 const events=row('-'+tag+'.jsonl').trim().split(/\r?\n/).map(JSON.parse);
 const r=check(extract(events),truth);
 assert.deepEqual(r.errors,[]);
 assert.deepEqual([r.ready,r.negatives,r.rows,r.sockets.rows,r.sockets.zeros],[22,4,49,12,24]);
 const positive=events.filter(e=>e.event==='present'&&e.rows>0);
 const reads=events.filter(e=>e.event==='scan_done').sort((a,b)=>a.scan-b.scan);
 assert.equal(reads.length,26);
 for(const [i,e] of reads.entries()){
  assert.equal(e.scan,i+1);
  assert.equal(e.card,i%2);
  assert.ok(e.current_generation&&e.ocr_ms>0);
 }
 const pairTimes=reads.filter(e=>e.card===1).map(e=>e.ocr_ms+reads[e.scan-2].ocr_ms);
 console.log(tag,'live cold focus/equipped',positive.slice(0,2).map(e=>e.ms),'cold pair OCR',pairTimes[0].toFixed(3));
 const hot=positive.slice(2).map(e=>e.ms);
 console.log(tag,'live hot',hot.length,three(hot),'max',Math.max(...hot),'>300ms',hot.filter(t=>t>300).length,
             '12 hot pairs OCR',three(pairTimes.slice(1)));
}
