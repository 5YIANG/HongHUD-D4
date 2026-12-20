const {test} = require("node:test");
const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");
const {resolve} = require("node:path");
const {gunzipSync} = require("node:zlib");
const vm = require("node:vm");
const {webcrypto} = require("node:crypto");
const read = path => readFileSync(resolve(__dirname,"../..",path));
const data = JSON.parse(gunzipSync(read("data/import-catalog.json.gz")));
const catalog = require("../../src/shared/catalog.json");
const importMaxroll = vm.runInThisContext(read("src/desktop/web/import/maxroll.js").toString());
const url = "https://maxroll.gg/d4/planner/kh52x506";
const fromDoc = value => importMaxroll({url,data,doc:{querySelector:()=>({textContent:JSON.stringify(value)})}});

// Selected fields from kh52x506, S16. Node and board lists shortened.
function fixture() {
    const board = (id,x,y,rotation,nodes,glyph) => ({
        id:"Paragon_Sorc_"+id,position:{x,y},rotation,nodes:Object.fromEntries(nodes.map(i=>[i,1])),
        glyph,glyphLevel:100
    });
    return {
        id:"kh52x506",game:"d4",season:"16",class:"Sorcerer",name:"Meteor Endgame Sorcerer",
        data:JSON.stringify({
            profiles:[{
                name:"0 to T12",class:0,items:{4:34,20:47,21:48},widgetNotes:{text:"not a build"},
                skillTree:{position:0,steps:[{name:"Step 1",data:[609,609,1104]}]},
                skillBar:["Sorcerer_Meteor"],enchants:["Sorcerer_Enchantment_Meteor","Sorcerer_Enchantment_Hydra"],
                warPlans:[[562,562,562],[],[],[],[712,551,549,563,688,690,705]],
                mercenary:{id:"MercenaryClass_ShieldBearer",tree:[489,552,481,556],
                    support:"MercenaryClass_BerserkerCrone",supportSkills:["Mercenary_BerserkerCrone_Bloodthirst","Sorcerer_Inferno"]},
                paragon:{position:0,steps:[{data:{boards:[
                    board("00",0,0,0,[10,136],"Rare_010_Dexterity_Main"),
                    board("08",0,-1,0,[230,430]),board("01",1,-2,2,[10,230]),
                    board("04",0,-2,0,[230]),board("02",1,-1,1,[210,430])
                ],order:[{board:"Paragon_Sorc_00",index:136}]}}]}
            }],items:{
                34:{id:"Helm_Legendary_Generic_053",power:900,upgrade:25,
                    explicits:[{nid:1829554,values:[1531]}],tempered:[{nid:1862295,values:[3000],greater:true,upgrade:1}],
                    aspects:[{nid:1215682,values:[30]}],horadric:{nid:2590208,values:[0.1]},
                    sockets:["Rune_Condition_Summons","Rune_Effect_Spiritborn_Vortex"]},
                47:{id:"Talisman_Seal_Legendary",power:900,explicits:[{nid:2546431,values:[0.2]}]},
                48:{id:"Talisman_Charm_Set_Sorc_01_02",power:900},
                90:{id:"unreferenced"}
            }
        })
    };
}
async function project(build) {
    let result;
    const readBuild = vm.runInNewContext(read("src/desktop/web/read_build.js").toString(),{
        crypto:webcrypto,TextEncoder,window:{ipc:{postMessage:value=>{result=JSON.parse(value);}}}
    });
    await readBuild("maxroll_test",catalog,false,{platform:"maxroll",url,data,build});
    assert.equal(result.error,undefined);
    return result.build;
}
test("Maxroll S16 dereferences the selected item pool and reorders parent boards before desktop projection",async()=>{
    const build = await fromDoc(fixture());
    const v = build.variants[0];
    assert.equal(build.season,16);
    assert.equal(build.char,"Sorcerer");
    assert.equal(v.variantId,"1");
    assert.equal(v.gear[0].mods[0].name,"S04_Armor");
    assert.deepEqual(v.gear[0].mods[1],{name:"Tempered_Generic_LifeMax_Tier3",value:3000,greater:true,critLevel:1});
    assert.equal(v.gear[0].sockets[1].type,"rune");
    assert.deepEqual(v.gear[0].horadric.rolls,[0.1]);
    assert.deepEqual(v.charms.map(c=>c.type),["HoradricSeal","Charm"]);
    assert.deepEqual(Object.keys(v.raw.items),["34","47","48"]);
    assert.equal(v.raw.profile.widgetNotes,undefined);
    assert.equal(v.skill["296998_2686060762"],1);
    assert.equal(v.skillOrder[1].rank,2);
    assert.equal(v.equipSkills[0].key,"sorcerer_meteor");
    assert.deepEqual(v.expertise,["sorcerer_meteor","sorcerer_hydra"]);
    assert.equal(v.warplan.Warplans_General[562],3);
    assert.equal(v.warplan.Warplans_Undercity[690],1);
    assert.equal(v.mercenary.spentMap.NPC_Mercenary_ShieldBearer_Provoke,1);
    assert.equal(v.raw.profile.mercenary.supportSkills[1],"Sorcerer_Inferno");
    assert.equal(v.mercenary.opportunity,"Sorcerer_Inferno");
    const projected = (await project(build)).variants[0];
    assert.equal(projected.totalPoints,3);
    assert.equal(projected.paragonTopologyComplete,true);
    assert.equal(projected.paragon[0].glyphs[0].name,"战术家");
    assert.equal(projected.paragon.find(b=>b.id==="Paragon_Sorc_01").connection.parent,"Paragon_Sorc_02");
    assert.equal(projected.source.raw.profile.paragon.steps[0].data.order[0].index,136);
});
test("Maxroll uses one-based visitor links after removing hidden profiles",async()=>{
    const input=fixture(), data=JSON.parse(input.data);
    const profile=data.profiles[0];
    data.profiles=[{...profile,hidden:true},profile,{...profile,name:"Endgame"}];
    const result=await fromDoc({...input,data});
    assert.deepEqual(result.variants.map(v=>[v.name,v.variantId]),[["0 to T12","1"],["Endgame","2"]]);
    await assert.rejects(fromDoc({...input,data:{profiles:[{...profile,hidden:true}]}}));
});
test("Maxroll loads only the matching D4 profile without credentials",async()=>{
    const result = await importMaxroll({url,data,fetch:async(target,opts)=>{
        assert.equal(target,"https://planners.maxroll.gg/profiles/d4/kh52x506");
        assert.equal(opts.credentials,"omit");
        assert.equal(opts.redirect,"error");
        return {ok:true,json:async()=>fixture()};
    }});
    assert.equal(result.variants.length,1);
    await assert.rejects(fromDoc({...fixture(),id:"different"}));
    await assert.rejects(fromDoc({...fixture(),game:"poe"}));
    await assert.rejects(importMaxroll({url:url.replace("maxroll.gg","maxroll.gg.example.com"),data}));
    await assert.rejects(fromDoc({...fixture(),data:'{"profiles":[]}'}));
});
test("unknown slots, unknown nodes and legacy skill maps stay raw without misleading targets",async()=>{
    const sample=fixture();
    sample.data=JSON.parse(sample.data);
    const p=sample.data.profiles[0];
    p.items={99:34,6:1024};
    p.skillTree.steps[0].data={609:7};
    p.paragon.steps[0].data.boards[0].nodes[1000]=1;
    p.warPlans=[[999999]];
    const {variants:[v],issues}=await fromDoc(sample);
    assert.deepEqual(v.gear,{});
    assert.equal(v.raw.profile.items[99],34);
    assert.deepEqual(v.raw.profile.skillTree.steps[0].data,{609:7});
    assert.equal(Object.keys(v.skill).length,0);
    assert.equal(Object.keys(v.warplan).length,0);
    assert.ok(issues.some(s=>s.includes("巅峰选点")));
    assert.ok(issues.some(s=>s.includes("装备实例")));
    assert.ok(issues.some(s=>s.includes("装备部位")));
});

test("December S16 planner records resolve client weapons, class glyphs and granted skills",async()=>{
    const record=async(id,char,profile,items={})=>{
        const value={id,game:"d4",class:char,season:"16",data:{profiles:[profile],items}};
        const result=await importMaxroll({url:"https://maxroll.gg/d4/planner/"+id,data,
            doc:{body:{textContent:JSON.stringify(value)}}});
        return result.variants[0];
    };
    const druid=await record("2v4n6c02","Druid",{
        spiritBoons:["Druid_Passive_Deer_02","Druid_Passive_Wolf_04"],items:{7:92},
        paragon:{position:0,steps:[{data:{boards:[{id:"Paragon_Druid_01",position:{x:0,y:-1},rotation:0,
            nodes:{},glyph:"Rare_050_Dexterity_Side",glyphLevel:100}]}}]}
    },{92:{id:"1HMace_Legendary_Generic_001",aspects:[{nid:2541850}]}});
    assert.equal(druid.gear[5].itemType,"Mace");
    assert.deepEqual(druid.expertise,druid.raw.profile.spiritBoons);
    assert.deepEqual(Object.values(druid.paragon.Paragon_Druid_01.glyph),["ParagonGlyph_050_Druid"]);
    const rogue=await record("iq3qx80u","Rogue",{
        specialization:"Rogue_Talent_Mechanic_T1_N2",items:{10:92,11:129,12:130}
    },{
        92:{id:"2HCrossbow_Legendary_Generic_001",aspects:[{nid:2542658}]},
        129:{id:"1HDagger_Legendary_Generic_005",aspects:[{nid:1186380}]},
        130:{id:"1HDagger_Legendary_Generic_005",aspects:[{nid:2574581}]}
    });
    assert.deepEqual([5,12,13].map(k=>rogue.gear[k].itemType),["Crossbow2H","Dagger","Dagger"]);
    assert.deepEqual(rogue.expertise,["Power_Rogue_Talent_Mechanic_T1_N2"]);
    const warlock=await record("4m7e6107","Warlock",{
        warlockShard:"Warlock_ClassMechanic_Ritualist",warlockFragment:"Warlock_ClassMechanic_Ritualist_A",
        skillBar:["Warlock_Command_Ritualist_Demon","Rogue_Stealth"],items:{7:21}
    },{21:{id:"1HFlail_Unique_Warlock_001"}});
    assert.equal(warlock.equipSkills[0].key,"warlock_command_valloch");
    assert.equal(warlock.equipSkills[1],null);
    assert.deepEqual(warlock.expertise,["Warlock_ClassMechanic_Ritualist","Warlock_ClassMechanic_Ritualist_A"]);
});
test("replay 14 visible S16 Maxroll profiles and exclude two hidden December profiles",{
    skip:!process.env.HONGHUD_MAXROLL_DECEMBER_REPLAY
}, async()=>{
    for(const [id,count,choices] of [["2v4n6c02",5,5],["iq3qx80u",5,1],["4m7e6107",2,2],["t57te00u",2,2]]){
        const value=readFileSync(resolve(process.env.HONGHUD_MAXROLL_DECEMBER_REPLAY,"max-"+id+".json"),"utf8");
        const build=await importMaxroll({url:"https://maxroll.gg/d4/planner/"+id,data,doc:{body:{textContent:value}}});
        const projected=await project(build);
        assert.equal(projected.variants.length,count);
        assert.deepEqual(projected.variants.map(v=>v.source.raw.profile.name),
            JSON.parse(JSON.parse(value).data).profiles.filter(p=>!p.hidden).map(p=>p.name));
        for(const v of projected.variants) {
            const source=v.source;
            const tree=source.raw.profile.skillTree;
            assert.equal(v.totalPoints,tree.steps[tree.position].data.length);
            assert.equal(source.expertise.length,choices);
            assert.equal(source.equipSkills.filter(Boolean).length,6);
            assert.ok(Object.values(source.gear).every(g=>g.itemType));
            assert.equal(v.paragonTopologyComplete,true);
            assert.equal(v.paragon.length,5);
            assert.ok(v.paragon.every(b=>b.glyphs.length===1));
        }
    }
});

test("replay all eight S16 Maxroll profiles through the shared projection",{
    skip:!process.env.HONGHUD_MAXROLL_REPLAY
}, async()=>{
    let total=0,refs=0,selected=0;
    for(const id of ["kc3plq0j","kh52x506","lf6ros0j","nq725t08"]){
        const value=readFileSync(resolve(process.env.HONGHUD_MAXROLL_REPLAY,"max-"+id+".json"),"utf8");
        const build=await importMaxroll({url:"https://maxroll.gg/d4/planner/"+id,data,doc:{body:{textContent:value}}});
        const projected=await project(build);
        for (const v of projected.variants) {
            total++;
            refs+=Object.keys(v.source.raw.items).length;
            assert.equal(v.totalPoints,83);
            assert.equal(v.unmatched,0);
            assert.equal(v.paragonTopologyComplete,true);
            assert.equal(v.paragon.length,5);
            for (const board of v.paragon) {
                selected+=board.selected.length;
                assert.equal(board.glyphs.length,1);
            }
        }
    }
    assert.deepEqual([total,refs,selected],[8,132,2433]);
});

test('Maxroll skips hidden rolls and preserves unsupported upgrade values in raw only',async()=>{
    const doc=fixture(),items=JSON.parse(doc.data);
    const helm=items.items[34];
    helm.upgrade=-1;
    helm.explicits.push({...helm.explicits[0],hidden:true,upgrade:1});
    helm.tempered[0].upgrade=2;
    doc.data=JSON.stringify(items);
    const v=(await fromDoc(doc)).variants[0];
    assert.equal(v.gear[0].quality,undefined);
    assert.equal(v.gear[0].mods.length,2);
    assert.equal(v.gear[0].mods[1].critLevel,undefined);
    assert.equal(v.raw.items[34].tempered[0].upgrade,2);
    assert.equal(v.raw.items[34].explicits[1].hidden,true);
});
