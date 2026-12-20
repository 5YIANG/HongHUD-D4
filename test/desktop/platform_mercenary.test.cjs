const {test} = require("node:test");
const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");
const {resolve} = require("node:path");
const {gunzipSync} = require("node:zlib");
const {webcrypto} = require("node:crypto");
const vm = require("node:vm");
const read = path => readFileSync(resolve(__dirname,"../..",path));
const data = JSON.parse(gunzipSync(read("data/import-catalog.json.gz")));
const webCatalog = vm.runInThisContext(read("src/desktop/web/import/web_catalog.js").toString());
const catalog = require("../../src/shared/catalog.json");

async function project(char,mercenaries,platform) {
    let result;
    const readBuild = vm.runInNewContext(read("src/desktop/web/read_build.js").toString(),{
        crypto:webcrypto,TextEncoder,window:{ipc:{postMessage:value=>{result=JSON.parse(value);}}}
    });
    const build = {char,variants:mercenaries.map(mercenary=>({mercenary}))};
    await readBuild("mercenary_test",catalog,false,{platform,data,build});
    assert.equal(result.error,undefined);
    return result.build.mercenaryCatalog.opportunities;
}

function whirlwind(api,triggerSkill="whirlwind",trigger) {
    const choices = ["ground-slam","raheirs-aegis","bastion","inspiration"]
        .map(slug=>({skill:{slug},actionType:"ACTIVATE"}));
    return api.mercenary("raheir-the-shieldbearer","aldkin-the-cursed-child",
        "field-of-languish",trigger,choices,triggerSkill,"Barbarian");
}

test("Mobalytics Whirlwind separates the player's cast from Aldkin's Field of Languish",async()=>{
    const api = webCatalog({data});
    const m = whirlwind(api);
    assert.equal(api.issues.size,0);
    assert.equal(m.spentMap.NPC_Mercenary_ShieldBearer_Valiance,1);
    assert.equal(m.spentMap.NPC_Mercenary_ShieldBearer_PassiveB3,1);
    assert.equal(m.skill,"Mercenary_CursedChild_Wither");
    assert.equal(m.opportunity,"Barbarian_Whirlwind");
    const opportunities = await project("Barbarian",[m,m],"mobalytics");
    assert.deepEqual(opportunities.slice(0,3),data.mercenary.opportunity);
    assert.deepEqual(opportunities.slice(3),[{key:"Barbarian_Whirlwind",icon:3374508764,desc:"旋风斩"}]);
});

test("Maxroll kh52x506 emits only confirmed Sorcerer trigger icons and labels",async()=>{
    const keys = ["Sorcerer_Inferno","Sorcerer_Meteor","Barbarian_Whirlwind","Sorcerer_Unknown"];
    const mercs = keys.map(opportunity=>({primary:"Mercenary_ShieldBearer",
        reinforcement:"Mercenary_BerserkerCrone",skill:"Mercenary_BerserkerCrone_Bloodthirst",opportunity}));
    const opportunities = await project("Sorcerer",mercs,"maxroll");
    assert.deepEqual(opportunities.slice(3),[294198,296998].map(id=>{
        const s = data.skills.find(s=>s.id===id);
        return {key:data.sno[id],icon:s.icon,desc:s.name};
    }));
});

test("Missing or conflicting evidence never defaults a cast trigger to any skill",()=>{
    const api = webCatalog({data});
    assert.equal(whirlwind(api,"meteor").opportunity,undefined);
    assert.equal(whirlwind(api,"whirlwind","Injured").opportunity,undefined);
    const missing = webCatalog({data:{...data,group:{}}});
    assert.equal(whirlwind(missing).opportunity,undefined);
    assert.equal(whirlwind(missing).skill,undefined);
    assert.ok(missing.issues.size);
});

test("Maxroll SkillKit dwIDs resolve all 72 selectable Powers within their own mercenary",async()=>{
    const importMaxroll = vm.runInThisContext(read("src/desktop/web/import/maxroll.js").toString());
    const kits = {
        BerserkerCrone:[547,548,549,550,551,552,553,554,555,556,557,558,559,560,561,562,563,564],
        BountyHunter:[547,548,549,550,551,552,553,554,555,556,557,558,559,560,561,562,563,564],
        CursedChild:[548,549,550,551,552,553,554,559,560,561,562,563,564,565,566,567,568,569],
        ShieldBearer:[481,483,489,542,552,555,556,557,558,559,564,565,566,567,568,569,570,571]
    };
    const profiles = Object.entries(kits).flatMap(([name,ids])=>ids.map(id=>({
        mercenary:{id:"MercenaryClass_"+name,tree:[id]}
    })));
    profiles.push({mercenary:{id:"MercenaryClass_CursedChild",tree:{553:1,560:0,999:1}}});
    profiles[0].skillTree = {steps:[{data:[609]}]};
    const textContent = JSON.stringify({id:"kh52x506",game:"d4",class:"Sorcerer",data:{profiles}});
    const build = await importMaxroll({url:"https://maxroll.gg/d4/planner/kh52x506",data,doc:{body:{textContent}}});
    const chosen = build.variants.map(v=>Object.keys(v.mercenary.spentMap).filter(key=>
        data.mercenary.skillTree.some(n=>n.mercenary===v.mercenary.primary&&!n.no_interact&&n.key===key)));
    assert.deepEqual(chosen.pop(),["mercenary_cursedChild_soulChain"]);
    assert.ok(chosen.every(keys=>keys.length===1));
    assert.equal(new Set(chosen.flat()).size,72);
});

test("InfinityBuilds barbarian-fL8P6vVSqI Subo tooltip IDs differ from client node positions",()=>{
    const api = webCatalog({data});
    const sample = (name,ids)=>api.mercenary(name,"raheir","Bastion","Injured",
        undefined,undefined,"Barbarian",ids);
    const m = sample("subo",[17,11,14,9]);
    assert.equal(m.skill,"NPC_Mercenary_ShieldBearer_Bastion");
    assert.equal(m.opportunity,"Opportunity_Cast_When_Health_Low");
    assert.deepEqual(m.spentMap,Object.fromEntries(["ConcussiveTrap","passiveA2","Volley","passiveA4","Perk"]
        .map(k=>["NPC_Mercenary_BountyHunter_"+k,1])));
    assert.equal(api.issues.size,0);
    assert.deepEqual(sample("subo",[999]).spentMap,{});
    assert.deepEqual(sample("aldkin",[17]).spentMap,{});
    assert.ok(api.issues.size);
});
