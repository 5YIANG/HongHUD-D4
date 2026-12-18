// Offline by default. --public follows only the sampled, published planner
// links, in a fresh headless context. No account, screenshots or writes.
const assert=require("node:assert/strict");
const {readFileSync}=require("node:fs");
const {join}=require("node:path");
const {createHash}=require("node:crypto");
const sample=require("../baselines/consumables-11.json");
const read=file=>JSON.parse(readFileSync(file,"utf8"));
const tag=s=>createHash("sha256").update(s,"utf8").digest("hex").slice(0,16);

function verify(){
    assert.equal(sample.base.length,10);
    assert.equal(sample.extra.length,29);
    const all=[...sample.base,...sample.extra];
    assert.equal(new Set(all.map(p=>p.bd)).size,39);
    const counts={empty:0,absent:0};
    for(const {bd,state,count} of all) {
        assert(/^[a-zA-Z0-9_-]{1,32}$/.test(bd));
        assert(Number.isInteger(count) && count>0 && Object.hasOwn(counts,state));
        counts[state]+=count;
    }
    assert.deepEqual(counts,{empty:169,absent:22});
    assert.deepEqual(sample.crafting.keys,Array.from({length:8},(_,i)=>"X2_HoradricCube_TuningStone_"+(i+1)));
    const rows=sample.catalog.rows;
    assert.equal(rows.length,95);
    assert.equal(new Set(rows.map(([k])=>k)).size,95);
    const collisions=key=>{
        const groups=new Map();
        for(const row of rows)groups.set(key(row),(groups.get(key(row))||0)+1);
        return [groups.size,[...groups.values()].filter(n=>n>1).length];
    };
    assert.deepEqual(collisions(r=>r[1]),[26,14]);
    assert.deepEqual(collisions(r=>r[1]+"/"+r[2]),[86,9]);
    assert.equal(rows.filter(r=>r[3]).length,86);
    const same=rows.filter(r=>r[1]===70441696 && r[2]===tag("坚韧药剂"));
    assert.deepEqual(same.map(r=>r[0]).sort(),["Item_Elixir_MaxLife","Item_Elixir_MaxLife_1"]);
    assert(same.every(r=>r[3]));
    console.log({builds:all.length,...counts,nonempty:0,oldKeys:rows.length,icons:26,reusedIcons:14,sameNameAndIcon:9});
}

function original(root,dir){
    const d=read(join(root,"dirs.json"));
    const keys=d.zhCN_crafting.filter(x=>x.type==="Consumable").map(x=>x.key);
    assert.deepEqual(keys,sample.crafting.keys);
    for (const c of sample.base) {
        const raw=read(join(root,c.bd+".json"));
        assert(raw.meta.is_public===true&&!raw.meta.deleted);
        assert.equal(raw.dirs.zhCN_crafting,sample.crafting.url);
        assert.equal(raw.variants.length,c.count);
        for(const [i,v] of raw.variants.entries()) {
            const s=read(join(dir,c.bd+"-"+(i+1)+".json"));
            assert.equal(s.variant,i);
            assert.equal(s.build.bd,c.bd);
            assert.equal(s.build.source.revision,c.revision);
            const source=s.build.variants[i].source;
            assert.equal(source.number,i+1);
            assert.deepEqual(source.elixirs,v.elixirs);
            assert.deepEqual(v.elixirs,[]);
        }
    }
    console.log("Checked source and selection for 55 variants.");
}

async function recheck(id) {
    const selected=sample.extra.filter(p=>!id||p.bd===id);
    assert(selected.length,"Use a sampled public code");
    const {chromium}=require("playwright-core");
    const browser=await chromium.launch({headless:true});
    try {
        const context=await browser.newContext({locale:"zh-CN",acceptDownloads:false,serviceWorkers:"block"});
        for(const c of selected){
            const page=await context.newPage();
            try {
                const link="https://www.d2core.com/d4/planner?bd="+c.bd;
                await page.goto(link,{waitUntil:"domcontentloaded",timeout:30000});
                await page.waitForSelector("#variant-tab-equipment",{timeout:12000});
                const actual=await page.evaluate(({bd,checkCatalog})=>{
                    const ssr=document.querySelector("#app")?.__vue_app__?.config.globalProperties.$store?.state?.ssr;
                    const b=ssr?.data?.["d4_build_"+bd]?.data;
                    if(location.origin!=="https://www.d2core.com" || location.pathname!=="/d4/planner" ||
                        b?.is_public!==true || b.deleted || !Array.isArray(b.variants)) throw Error("Not a public plan");
                    const states=b.variants.map(v=>!Object.hasOwn(v,"elixirs")?"absent":
                        Array.isArray(v.elixirs)&&v.elixirs.length===0?"empty":"review");
                    const result={bd,season:b.season,revision:b._updateTime?String(b._updateTime):null,states};
                    if(checkCatalog){
                        result.url=ssr.dataUrls.zhCN_elixir;
                        result.rows=Object.values(ssr.data.zhCN_elixir??ssr.data[result.url])
                            .map(r=>[r.key,r.icon,r.name,r.desc.includes("已经失去了效力")]);
                    }
                    return result;
                },{bd:c.bd,checkCatalog:c.bd===sample.catalog.sample});
                assert.equal(actual.season,c.season,link);
                assert.equal(actual.revision,c.revision,"Revision changed: "+link);
                assert.deepEqual(actual.states,Array(c.count).fill(c.state),link);
                if(actual.rows){
                    assert.equal(actual.url,sample.catalog.url);
                    assert.deepEqual(actual.rows.map(([k,i,n,d])=>[k,i,tag(n),d]),sample.catalog.rows);
                }
                console.log(link,c.season,c.count,c.state);
            } finally {await page.close();}
            await new Promise(r=>setTimeout(r,480));
        }
    } finally {await browser.close();}
}
verify();
const [first,second]=process.argv.slice(2);
if(first==="--public")recheck(second).catch(e=>{console.error(e);process.exitCode=1;});
else if(first)original(first,second);
