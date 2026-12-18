// Recompute 01 + desktop selection independently of the runtime resolver.
const assert = require("node:assert/strict");
const {readFileSync, writeFileSync} = require("node:fs");
const {join} = require("node:path");
const fixture = join(__dirname, "../baselines/mercenary-11.json");
const builds = { "25At":7,"25BM":6,"25Cq":5,"25GM":5,"25I3":10,
    "25Ks":4,"25xA":8,"25xz":7,"26b0":2,"26c7":1 };
const read = f => JSON.parse(readFileSync(f, "utf8"));
function only(rows, test) {
    const filtered = rows.filter(test);
    assert.equal(filtered.length, 1);
    return filtered[0];
}
function catalogCheck(c, raw) {
    assert.equal(c.members.length, 4);
    assert.equal(c.opportunities.length, 3);
    const keys = new Set(), ids = new Set();
    for (const m of c.members) {
        assert.equal(m.nodes.length, 19);
        if (raw) {
            const owner = only(raw.mecenaries, e => e.key === m.key);
            assert.equal(m.name, owner.name);
            assert.equal(m.typeName, owner.typeName);
        }
        for (const n of m.nodes) {
            const {skill} = n;
            assert.equal(n.key, skill.key);
            assert.equal(m.key, skill.char);
            assert(!keys.has(n.key) && !ids.has(skill.id));
            keys.add(n.key); ids.add(skill.id);
            assert.equal(n.total_rank, skill.ranks);
            assert.equal(n.no_interact, n.section === 0);
            only(m.nodes, x => x.id === n.id);
            for (const id of n.choice ?? []) assert(only(m.nodes,x => x.id === id).choice.includes(n.id));
            for (const id of n.pre_req ?? []) assert(only(m.nodes,x => x.id === id).section < n.section);
            if (raw) {
                const t = only(raw.skillTree,x => x.mercenary === m.key && x.key === n.key);
                const s = only(raw.skills,x => x.char === m.key && x.key === n.key);
                for (const k of ["id","key","section","group","active_rank","total_rank","no_interact",
                    "global_req","choice","pre_req","left","top"]) assert.deepEqual(n[k],t[k]);
                for (const k of ["id","key","char","name","active","icon","ranks"]) assert.equal(skill[k],s[k]);
            }
        }
    }
    if (raw) assert.deepEqual(c.opportunities, raw.opportunity.map(({key,icon,desc}) => ({key,icon,desc})));
}
async function collect(root, dir) {
    const {replay} = require("../desktop/import_fixture.cjs");
    const raw = read(join(root,"dirs.json")).zhCN_mercenary;
    const plans = [];
    let url, catalog;
    for (const [bd,count] of Object.entries(builds)) {
        const {sample,result} = await replay(root,bd);
        assert.equal(sample.meta.is_public, true);
        assert(!sample.meta.deleted && !result.error);
        assert.equal(result.build.variants.length,count);
        assert(Buffer.byteLength(JSON.stringify(result)) < 4_000_000);
        const c = result.build.mercenaryCatalog;
        if (bd === "26b0") assert.equal(c, undefined);
        else {
            catalogCheck(c,raw);
            catalog ??= c;
            assert.deepEqual(catalog,c);
        }
        url ??= sample.dirs.zhCN_mercenary;
        assert.equal(result.build.source.catalogs.mercenary,url);
        const choices = [];
        for (let i=0; i<count; ++i) {
            const s = read(join(dir,bd+"-"+(i+1)+".json"));
            assert.equal(s.variant,i);
            assert.equal(s.build.bd,bd);
            assert.equal(s.build.source.revision,result.build.source.revision);
            assert.equal(s.build.source.catalogs.mercenary,url);
            const v = s.build.variants[i].source;
            assert.equal(v.number,i+1);
            assert.deepEqual(v.mercenary,sample.variants[i].mercenary);
            assert.deepEqual(v.mercenary,result.build.variants[i].source.mercenary);
            if (s.build.mercenaryCatalog) assert.deepEqual(s.build.mercenaryCatalog,c);
            choices.push(v.mercenary);
        }
        plans.push({bd,revision:result.build.source.revision,choices});
    }
    return {url,catalog,plans};
}
function verify({plans,catalog}) {
    catalogCheck(catalog);
    const counts={plans:0,empty:0,hosts:0,nodes:0,clickable:0,reinforcements:0,timed:0,
        unstated:0,orphan:0,primaryOnly:0};
    const branches=new Set();
    assert.deepEqual(Object.fromEntries(plans.map(p=>[p.bd,p.choices.length])),builds);
    for (const {bd,choices} of plans) for (const [i,p] of choices.entries()) {
        ++counts.plans;
        if (!Object.keys(p).length) {++counts.empty;continue;}
        const owner = only(catalog.members,m => m.key === p.primary);
        ++counts.hosts;
        const order = Object.entries(p.spentMap).map(([key,rank])=>{
            const n=only(owner.nodes,x=>x.key===key);
            assert.equal(rank,1);
            assert(rank <= n.total_rank);
            ++counts.nodes;
            if (!n.no_interact) ++counts.clickable;
            return n;
        }).sort((a,b)=>a.section-b.section);
        assert.deepEqual(order.map(n=>n.section),[0,1,2,3,4]);
        for(const n of order) {
            assert(order.filter(o=>o.section<n.section && !o.no_interact).length>=n.global_req);
            if(n.pre_req) assert(order.some(o=>n.pre_req.includes(o.id)));
            if(n.choice) assert(!order.some(o=>n.choice.includes(o.id)));
        }
        branches.add(owner.key+"/"+order.map(o=>o.id).join("/"));
        if(!p.reinforcement){
            assert.equal(p.skill,"");
            if(p.opportunity){++counts.orphan;assert.equal(bd+"-"+(i+1),"25At-6");}
            else ++counts.primaryOnly;
            continue;
        }
        const support=only(catalog.members,m=>m.key===p.reinforcement);
        assert.notEqual(owner.key,support.key);
        assert(only(support.nodes,n=>n.key===p.skill).skill.active);
        ++counts.reinforcements;
        if(p.opportunity) {
            only(catalog.opportunities,o=>o.key===p.opportunity);
            ++counts.timed;
        } else ++counts.unstated;
    }
    assert.deepEqual(counts,{plans:55,empty:3,hosts:52,nodes:260,clickable:208,reinforcements:46,
        timed:37,unstated:9,orphan:1,primaryOnly:5});
    assert.equal(branches.size,9);
    console.log({...counts,branches:branches.size});
}
if (require.main === module) (async()=>{
    const [root,dir,mode]=process.argv.slice(2);
    const sample = root ? await collect(root,dir) : read(fixture);
    verify(sample);
    if(root && mode==="--write") writeFileSync(fixture,JSON.stringify(sample)+"\n");
    else if(root) assert.deepEqual(sample,read(fixture));
})().catch(e=>{console.error(e);process.exitCode=1;});
