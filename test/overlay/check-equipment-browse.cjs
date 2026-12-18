// 08/09. node test/overlay/check-equipment-browse.cjs <affix.jsonl> <truth.json>
// --list <affix.jsonl> prints observations for review, never a reference answer.
// Truth is an array in hover order. Each card is [role, slot, cropX, rowCenters].
// E.g. [{"point":[1945,1015],"cards":[[0,"胸甲",1350,[523,588]],[1,"胸甲",813,[483,519]]]}]
// Optional fifth field: {power:[789,900],sockets:[["Rune(Pair)",564],...]}.
// "sockets":[] explicitly requires a logged zero. Omitting sockets skips this
// comparison for legacy traces. Row centers never include socket markers.
// --movements merges only adjacent same-point segments before any submit.
// [] means no new submit. A zero-row read is a card with [] centers. Use hidden:true
// for a blank that must revoke the previous pair. No pointer-implied classification.
const assert = require('node:assert/strict');
const {readFileSync} = require('node:fs');

const lines = path => readFileSync(path,'utf8').replace(/^\uFEFF/,'').trim().split(/\r?\n/).map(JSON.parse);
const ms = n => Number.isFinite(n) ? +n.toFixed(3) : null;
const close = (a,b,d) => Number.isFinite(a) && Number.isFinite(b) && Math.abs(a-b) <= d;

const kinds = new Set(['Gem','Rune(Pair)','Rune(Condition)','Rune(Effect)','Rune(Overflow)']);

function socketRows(event,crop,fail) {
    if (!Object.hasOwn(event,'socket_marks')) return;
    const rows=[];
    const invalid=()=>fail('invalid socket marker '+event.scan);
    if (!Array.isArray(event.socket_marks)) { invalid(); return; }
    const [left,top,width,height]=crop;
    for (const mark of event.socket_marks) {
        if (!Array.isArray(mark) || mark.length!==5 || !kinds.has(mark[0]) ||
            !mark.slice(1).every(Number.isInteger)) { invalid(); continue; }
        const [kind,x,y,w,h]=mark;
        const center=y+h/2;
        if (!(w>0 && h>4 && left<=x && top<=y && x+w<=left+width && y+h<=top+height &&
            x+w<=event.header_x) || rows.some(r=>close(center,r[1],8)) ||
            event.row_centers.some(c=>close(center,c,8))) invalid();
        rows.push([kind,center]);
    }
    return rows;
}

function extract(events) {
    const groups=[], scans=new Map(), errors=[];
    let g;
    const fail = msg => errors.push('hover '+groups.length+' '+msg);
    for (const e of events) {
        if (e.event === 'hover') {
            if (g) fail('missing hover_end');
            g = {point:e.point,start:e.start_ms,cards:[],submitted:[],hidden:false,rail:[],duration:null};
            groups.push(g);
        } else if (e.event === 'scan') {
            if (!g || scans.has(e.scan)) fail('orphan or duplicate dispatch '+e.scan);
            scans.set(e.scan,{owner:g,dispatch:e});
        } else if (e.event === 'scan_done') {
            const scan=scans.get(e.scan);
            if (!scan || scan.done) {
                fail('orphan or duplicate reply '+e.scan);
                continue;
            }
            scan.done=e;
            if (!e.current_generation && e.changed) fail('applied stale generation '+e.scan);
            if (scan.owner!==g && e.changed) fail('applied previous hover '+e.scan);
        } else if (e.event === 'hidden' && g) {
            if (g.cards.length) fail('vanished after submit');
            g.hidden=true;
        } else if (e.event === 'present') {
            const scan=scans.get(e.scan);
            const reply=scan?.done;
            if (!g || !reply || scan.owner!==g || scan.shown || !reply.changed ||
                !reply.current_generation || reply.result!=='view' || e.card!==reply.card) {
                fail('unverified or duplicate submit '+e.scan);
                continue;
            }
            scan.shown=true;
            if (e.rows!==e.row_centers.length || ![0,1].includes(e.card)) fail('invalid rows/side '+e.scan);
            const [x,y,w,h]=reply.crop;
            if (e.header_x!=null && !(x<=e.header_x && e.header_x<x+w)) fail('header on wrong card '+e.scan);
            if (e.row_centers.some(c=>!(y<=c && c<y+h))) fail('row outside card '+e.scan);
            const sent=scan.dispatch;
            if (!(sent.frame_ms>=0 && sent.frame_ms<=sent.hover_ms && sent.hover_ms<=e.ms)) {
                fail('invalid timing '+e.scan);
            }
            if (e.readable_ms!=null && !(Number.isFinite(e.readable_ms) &&
                e.readable_ms>=0 && e.readable_ms<=e.ms)) fail('invalid readable time '+e.scan);
            const sockets=socketRows(e,reply.crop,fail);
            g.cards.push([e.card,e.slot,x,e.row_centers]);
            g.submitted.push({scan:e.scan,side:e.card,ms:ms(e.ms),age:ms(e.ms-sent.frame_ms),
                frame:ms(sent.frame_ms),dispatch:ms(sent.hover_ms),queue:ms(reply.queue_ms),
                ocr:ms(reply.ocr_ms),match:ms(reply.match_ms),draw:ms(e.draw_ms),
                power:e.power,sockets,readable:ms(e.readable_ms),trigger:sent.scanner?.ready});
        } else if (e.event === 'hover_end') {
            if (!g) {fail('orphan hover_end'); continue;}
            if (!g.point.every((x,i)=>e.point[i]===x)) fail('changed point');
            if (![0,1].every(i=>g.cards.some(c=>c[0]===i)===e.presented[i])) fail('inconsistent submit flags');
            g.duration=ms(e.ms);
            if (g.submitted.some(v=>v.ms>g.duration)) fail('submit after hover_end');
            // The two vertical rails may change length on an unchanged glove.
            // Report geometry only. Identity still requires an independent label.
            let last;
            for (const f of e.scanner_frames.filter(f=>f.located && f.candidate_since_ms!=null)) {
                const [x,y,w,h]=f.located;
                if (last) {
                    const [l,t,u,v]=last.located;
                    if (close(x,l,45) && close(w,u,45) && Math.max(Math.abs(t-y),Math.abs(t+v-y-h))>=64) {
                        g.rail.push({ms:ms(f.started_ms),from:last.located,to:f.located,
                            sameCandidate:f.candidate_since_ms===last.candidate_since_ms});
                    }
                }
                last=f;
            }
            g=undefined;
        }
    }
    if (g) fail('missing final hover_end');
    let discarded=0;
    for (const [n,s] of scans) {
        if (!s.done) errors.push('missing reply '+n);
        else if (s.done.changed && s.done.result==='view' && !s.shown) errors.push('missing submit '+n);
        else if (!s.done.current_generation) discarded++;
    }
    return {groups,scans:scans.size,discarded,errors};
}

// Only for routes annotated as distinct movements. A temporary scene loss
// must not reset the clock or hide a second submission for the same item.
function movements(data) {
    const groups=[];
    for (const g of data.groups) {
        const last=groups.at(-1);
        if (!last || !last.point.every((x,i)=>x===g.point[i])) {
            groups.push({...g,segments:1});
            continue;
        }
        const gap=g.start-last.start;
        assert(Number.isFinite(gap) && gap>=last.duration-.002,'missing or non-monotonic hover clock');
        assert(!last.cards.length,'lost scene after submission');
        const fromStart=v=>ms(v+gap);
        last.segments++;
        last.duration=fromStart(g.duration);
        last.hidden ||= g.hidden;
        last.cards=g.cards;
        last.rail=last.rail.concat(g.rail.map(r=>({...r,ms:fromStart(r.ms)})));
        last.submitted=g.submitted.map(v=>({...v,ms:fromStart(v.ms),
            frame:fromStart(v.frame),dispatch:fromStart(v.dispatch),
            readable:v.readable==null ? null : fromStart(v.readable)}));
    }
    return {...data,groups};
}

function timing(values) {
    const sorted=values.filter(Number.isFinite).sort((a,b)=>a-b);
    const rank=p=>sorted[Math.ceil(p*sorted.length)-1]??null;
    return {n:sorted.length,p50:rank(.5),p95:rank(.95),over300:sorted.filter(v=>v>300).length};
}

// Keep the two sides and explicit zeroes apart. readable_ms tracks the
// first equipment line. A sockets-only submission has no such estimate.
function sideTimings(submitted) {
    const timed=submitted.filter(v=>v.positive);
    const readable=timed.filter(v=>v.readable!=null);
    return {
        submit:timing(timed.map(v=>v.ms)),
        zero:timing(submitted.filter(v=>!v.positive).map(v=>v.ms)),
        readable:timing(readable.map(v=>v.readable)),
        readToSubmit:timing(readable.map(v=>ms(v.ms-v.readable))),
        age:timing(timed.map(v=>v.age)),
        fade:timed.filter(v=>v.trigger==='fade').length,
    };
}

function check(data, truth) {
    assert(Array.isArray(truth) && truth.length);
    const errors=[...data.errors], times=[], sides=[[],[]];
    const sockets={sides:0,zeros:0,unknown:0,unscored:0,expected:0,rows:0,missed:0,extras:0};
    let expected=0, positives=0, negatives=0, rows=0, missed=0, timeouts=0, extras=0;
    if (truth.length!==data.groups.length) errors.push('expected '+truth.length+' hovers, got '+data.groups.length);
    for (const [i,t] of truth.entries()) {
        const g=data.groups[i];
        const fail = msg => errors.push((i+1)+' '+(t.label||'')+' '+msg);
        assert(t.point.length===2 && t.cards.length<=2 && new Set(t.cards.map(c=>c[0])).size===t.cards.length);
        if (!g || !t.point.every((v,j)=>close(g.point[j],v,12))) fail('wrong or missing pointer');
        if (t.hidden && !g?.hidden) fail('missing withdrawal');
        if (t.rail && (!g?.rail.length || g.rail.some(r=>!r.sameCandidate))) fail('missing or reset rail change');
        const seen=new Set();
        for (const [side,slot,x,ys,proof={}] of t.cards) {
            assert([0,1].includes(side) && typeof slot==='string' && Number.isFinite(x) && Array.isArray(ys));
            const wanted=proof.sockets;
            if (wanted!==undefined) {
                assert(Array.isArray(wanted) && wanted.every(r=>Array.isArray(r) && r.length===2 &&
                    kinds.has(r[0]) && Number.isFinite(r[1])), 'bad socket truth');
                sockets.sides++;
                sockets.expected+=wanted.length;
            }
            expected++;
            const positive=!!(ys.length || wanted?.length);
            if (positive) positives++; else negatives++;
            const j=g?.cards.findIndex(c=>c[0]===side)??-1;
            const card=g?.cards[j], v=g?.submitted[j];
            if (card) seen.add(j);
            const timely=v?.ms>0 && v.ms<=1200;
            if (!timely) {fail('missing or late side '+side); timeouts++;}
            const correctPower=!Object.hasOwn(proof,'power') ||
                (Array.isArray(proof.power) && proof.power.length===2 && Array.isArray(v?.power) &&
                v.power.length===2 && proof.power.every((n,i)=>Number.isInteger(n) && n===v.power[i]));
            if (!card || card[1]!==slot || !close(x,card[2],50) || !correctPower) {
                fail('missing or wrong card '+side);
                missed+=ys.length;
                extras+=card?.[3].length??0;
                sockets.missed+=wanted?.length??0;
                sockets.extras+=v?.sockets?.length??0;
                continue;
            }
            let verified=true;
            if (wanted===undefined) {
                sockets.unscored++;
            } else if (!v.sockets) {
                sockets.unknown++;
                sockets.missed+=wanted.length;
                fail('missing socket evidence on side '+side);
                verified=false;
            } else {
                const available=v.sockets.slice().sort((a,b)=>a[1]-b[1]);
                let hits=0;
                for (const [kind,y] of wanted.slice().sort((a,b)=>a[1]-b[1])) {
                    const k=available.findIndex(([actual,c])=>actual===kind && close(y,c,8));
                    if (k>=0) {hits++;available.splice(k,1);}
                }
                sockets.rows+=hits;
                sockets.missed+=wanted.length-hits;
                sockets.extras+=available.length;
                if (hits!==wanted.length || available.length) {
                    fail('wrong socket rows on side '+side);
                    verified=false;
                } else if (!wanted.length && timely) sockets.zeros++;
            }
            const left=card[3].slice().sort((a,b)=>a-b);
            let matched=0;
            for (const y of ys.slice().sort((a,b)=>a-b)) {
                const k=left.findIndex(actual=>close(y,actual,8));
                if (k>=0) {matched++; left.splice(k,1);}
            }
            missed+=ys.length-matched;
            rows+=matched;
            extras+=left.length;
            if (matched!==ys.length || left.length) fail('wrong rows on side '+side);
            else if (timely && verified) {
                if (positive) times.push(v.ms);
                sides[side].push({...v,positive});
            }
        }
        for (const [j,card] of (g?.cards??[]).entries()) if (!seen.has(j)) {
            fail('unexpected submit '+g.submitted[j].scan);
            extras+=card[3].length;
            sockets.extras+=g.submitted[j].sockets?.length??0;
        }
    }
    const {p50,p95,over300}=timing(times);
    return {expected,positives,negatives,ready:times.length,rows,missed,extras,timeouts,
        p50,p95,over300,sockets,focus:sideTimings(sides[0]),equipped:sideTimings(sides[1]),errors};
}

if (require.main===module) {
    const args=process.argv.slice(2);
    const merge=args[0]==='--movements';
    if (merge) args.shift();
    const [input,reference]=args;
    const listing=input==='--list';
    const raw=extract(lines(listing?reference:input));
    const data=merge ? movements(raw) : raw;
    if (!listing) {
        const result=check(data,JSON.parse(readFileSync(reference,'utf8').replace(/^\uFEFF/,'')));
        data.result=result;
        if (result.errors.length) process.exitCode=1;
    }
    console.log(JSON.stringify(data,null,2));
}
module.exports={extract,check,movements};
