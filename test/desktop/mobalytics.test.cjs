const test=require("node:test");
const assert=require("node:assert/strict");
const {readFileSync,existsSync}=require("node:fs");
const {join}=require("node:path");
const {gunzipSync}=require("node:zlib");
const {runInNewContext}=require("node:vm");
const data=JSON.parse(gunzipSync(readFileSync(join(__dirname,"../../data/import-catalog.json.gz"))));
const load=name=>runInNewContext(readFileSync(join(__dirname,"../../src/desktop/web/import",name+".js"),"utf8"));
const read=load("mobalytics");
const url="https://mobalytics.gg/diablo-4/builds/barbarian-whirl-wind-barb";
async function replay(values,char="Barbarian") {
    const docData={tags:{data:[{groupSlug:"class",slug:char.toLowerCase(),name:char},{groupSlug:"season",name:"Season 16"}]},
        data:{name:"Whirlwind",childrenVariants:[{id:5,title:"Selig"}],buildVariants:{values},lootFilter:"filter"}};
    const state={accountStore:{private:"do not copy"},queries:[{userGeneratedDocumentBySlug:{data:docData}}]};
    const ctx={data,url,doc:{querySelectorAll:()=>[{textContent:"window.__PRELOADED_STATE__="+JSON.stringify(state)+";"}]}};
    ctx.catalog=load("web_catalog")(ctx);
    return JSON.parse(JSON.stringify(await read(ctx)));
}
// Reduced public Whirlwind records. Variants use document IDs, not positions.
test("Mobalytics retains variant identities and maps skills, paragon, equipment and warplan",async()=>{
    const r=await replay([{id:5,genericBuilder:{slots:[
        {gameSlotSlug:"chest-armor",gameEntity:{type:"aspects",title:"Juggernaut's Aspect",
            modifiers:{gearStats:[{id:"strength",isGreater:false},{id:"maximum-resource",isGreater:true,isMasterwork:true}],
                temperingStats:[{id:"worldly-endurance-armor",isGreater:true,isMasterwork:false}],
                socketStats:[{slug:"cir"},{slug:"ohm"}]}}}]},
        assignedSkills:{skills:[{position:1,skill:{slug:"whirlwind"},weaponArsenalSlot:{slug:"bludgeoning-weapon"}}]},
        equipmentPriorityList:[{slug:"gohrs-devastating-grips",notes:"do not copy"}],
        skillTree:{skills:[{actionType:"ACTIVATE",skill:{slug:"whirlwind"}}]},
        paragon:{boards:[{board:{slug:"barbarian-starter-board"},x:0,y:0,rotation:0}],
            nodes:[{slug:"barbarian-starter-board-x11-y15"}]},
        mercenary:{primaryMercenary:{slug:"raheir-the-shieldbearer"},reinforcementMercenary:{slug:"aldkin-the-cursed-child"},
            skill:{slug:"field-of-languish"},skillTree:[{actionType:"ACTIVATE",skill:{slug:"ground-slam"}}]},
        warPlan:{warplanTrees:[{warplanTree:{slug:"tree-of-whispers"},warplanNodes:[{slug:"simple-gifts"}]}]}},
        {id:"v-2",skillTree:null,paragon:null,mercenary:null,warPlan:null}]);
    assert.equal(r.char,"Barbarian");
    assert.equal(r.season,16);
    const [v,b]=r.variants;
    assert.equal(v.variantId,"5");
    assert.equal(v.name,"Selig");
    assert.equal(v.gear[1].key,"Affix_legendary_generic_117");
    assert.equal(v.gear[1].mods[0].name,"S04_CoreStat_Strength");
    assert.deepEqual(v.gear[1].mods[1],{name:"S04_Resource_Max_AllClasses",greater:true,critLevel:1});
    assert.deepEqual(v.gear[1].mods[2],{name:"Tempered_Generic_Armor_Tier3",greater:true});
    assert.equal(v.gear[1].sockets[0].key,"Rune_Condition_CastRepeatSkill");
    assert.equal(v.skill[206435],1);
    assert.equal(v.equipSkills[0].arsenal,"blunt");
    assert.deepEqual(v.paragon.Paragon_Barb_00.data,["14_10_StartNodeBarb"]);
    assert.equal(v.mercenary.spentMap.NPC_Mercenary_ShieldBearer_GroundSlam,1);
    assert.equal(v.mercenary.skill,"Mercenary_CursedChild_Wither");
    assert.equal(v.warplan.Warplans_Whispers[712],1);
    assert.equal(v.raw.lootFilter,"filter");
    assert.equal(b.raw.skillTree,null);
    assert.equal(b.variantId,"v-2");
    assert.ok(!JSON.stringify(r).includes("do not copy"));
});
test("S16 Rogue uses the verified Earthstriker affix and leaves splinter ranks unspecified",async()=>{
    const modifiers={kulleanTransfiguredStats:[{id:"earthstrikers-aspect-rogue"}],
        transfiguredStats:[{id:"all-skills"}],
        socketStats:[{type:"gems",slug:"splinter-of-the-black-soulstone"}]};
    const slots=[{gameSlotSlug:"amulet",gameEntity:{type:"aspects",title:"Accelerating Aspect",modifiers}}];
    const build=await replay([{id:"1",genericBuilder:{slots}}],"Rogue");
    const item=build.variants[0].gear[8];
    assert.equal(item.transfiguredAspect,"Affix_legendary_barb_014_x2");
    assert.deepEqual(item.mods,[{name:"X2_Transfiguration_SkillRankBonus_AllSkills"}]);
    assert.deepEqual(item.gemTypes,["splinter-of-the-black-soulstone"]);
    assert.deepEqual(item.sockets,[]);
    const other=await replay([{id:"1",genericBuilder:{slots}}],"Sorcerer");
    assert.equal(other.variants[0].gear[8].transfiguredAspect,undefined);
    slots[0].gameSlotSlug="gloves";
    modifiers.transfiguredStats.push({id:"shadow-shadow-damage"},{id:"shocking-lightning-damage"});
    const gloves=await replay([{id:"1",genericBuilder:{slots}}],"Rogue");
    assert.deepEqual(gloves.variants[0].gear[2].mods,[{name:"X2_Transfiguration_DamageTypePercent_Shadow"}]);
});

test("Mobalytics honors REFUND and suppresses inconsistent paths",async()=>{
    const add={actionType:"ACTIVATE",skill:{slug:"leap-earthshatter"}};
    const refund={...add,actionType:"REFUND"};
    const r=await replay([{id:"1",skillTree:{skills:[add,refund]}},{id:"2",skillTree:{skills:[refund]}}]);
    assert.equal(r.variants[0].skillOrder[1].remove,true);
    assert.match(r.variants[0].skillOrder[1].id,/^\d+_\d+$/);
    assert.equal(r.variants[0].skillOrder[1].rank,0);
    assert.equal(r.variants[1].skillOrder,undefined);
    assert.ok(r.issues.length);
});
test("Mobalytics pairs only two confirmed interior endpoints across rotated board boundaries",async()=>{
    const boards=[
        {board:{slug:"barbarian-starter-board"},x:0,y:0,rotation:0},
        {board:{slug:"barbarian-warbringer"},x:-1,y:0,rotation:270,glyph:{slug:"barbarian-wrath"},glyphLevel:100},
        {board:{slug:"barbarian-blood-rage"},x:-1,y:1,rotation:270}
    ];
    const nodes=["starter-board-x11-y2","warbringer-x2-y11","warbringer-x11-y20","blood-rage-x11-y2"]
        .map(s=>({slug:"barbarian-"+s}));
    const r=await replay([{id:"5",paragon:{boards,nodes}},{id:"1",paragon:{boards,nodes:nodes.slice(0,3)}}]);
    const p=r.variants[0].paragon;
    assert.equal(p.Paragon_Barb_07.parent,"Paragon_Barb_00");
    assert.equal(p.Paragon_Barb_02.parent,"Paragon_Barb_07");
    assert.equal(p.Paragon_Barb_02.x,1);
    assert.equal(p.Paragon_Barb_02.y,-1);
    assert.deepEqual(Object.values(p.Paragon_Barb_07.glyph),["ParagonGlyph_030"]);
    assert.equal(r.variants[1].paragon.Paragon_Barb_02,undefined);
    assert.equal(r.variants[1].raw.paragon.boards.length,3);
});
test("S16 Minion Leveling ignores a default empty starter but keeps a partially selected board",async()=>{
    const boards=[
        {board:{slug:"necromancer-starter-board"},x:0,y:0,rotation:0,glyph:null,glyphLevel:100},
        {board:{slug:"necromancer-flesh-eater"},x:-2,y:-1,rotation:270}
    ];
    const nodes=[{slug:"necromancer-flesh-eater-x2-y11"}];
    const {variants}=await replay([{id:"1",paragon:{boards,nodes}},{id:"2",paragon:{boards,nodes:[]}}],"Necromancer");
    assert.deepEqual(Object.keys(variants[0].paragon),["Paragon_Necro_03"]);
    assert.equal(variants[0].paragon.Paragon_Necro_03.data.length,1);
    assert.equal(variants[0].paragon.Paragon_Necro_03.parent,undefined);
    assert.deepEqual(variants[1].paragon,{});
});

const firewallLinks=[{parent:"Paragon_Sorc_08",direction:[0,-1]},{parent:"Paragon_Sorc_03",direction:[-1,0]}];
test("S16 Firewall retains both required entrances only for separate paths with verified nodes",async()=>{
    const boards=[["starter-board",0,0,0],["enchantment-master",-1,0,0],["fundamental-release",-1,1,90],
        ["static-surge",-2,1,0],["burning-instinct",-2,0,180]]
        .map(([slug,x,y,rotation])=>({board:{slug:"sorcerer-"+slug},x,y,rotation}));
    const nodes=boards.flatMap(({board},i)=>[[[11,2]],[[11,20],[20,11],[11,2]],[[11,20],[2,11]],
        [[11,20],[2,11]],[[11,2],[2,11]]][i].map(([x,y])=>({slug:board.slug+"-x"+x+"-y"+y})));
    const {variants}=await replay([{id:"1",paragon:{boards,nodes}},
        {id:"2",paragon:{boards,nodes:[...nodes,{slug:"sorcerer-burning-instinct-x999-y11"}]}}],"Sorcerer");
    assert.deepEqual(variants[0].paragon.Paragon_Sorc_05.connections,firewallLinks);
    assert.equal(variants[1].paragon.Paragon_Sorc_05.connections,undefined);
});

const captures=join(__dirname,"../../.local/articles/all20");
const firewall=join(captures,"mo_f7cfdb8d34008912238083857e7f.json");
const minion=join(captures,"mo_e95625f6d665efd455abd840d597.json");
test("74542 replay of Firewall and Minion Leveling board paths",{skip:!existsSync(firewall)||!existsSync(minion)},async()=>{
    assert.equal(data.build,74542);
    const records=file=>JSON.parse(readFileSync(file,"utf8")).variants.map(v=>v.source.raw);
    const {variants}=await replay(records(firewall),"Sorcerer");
    assert.equal(variants[0].paragon.Paragon_Sorc_05.parent,"Paragon_Sorc_03");
    for(const v of variants.slice(1)) {
        const last=v.paragon.Paragon_Sorc_05;
        assert.deepEqual(last.connections,firewallLinks);
        assert.equal(last.parent,undefined);
        assert.deepEqual(last.data.filter(k=>k.endsWith("Generic_Gate")),["0_10_Generic_Gate","10_0_Generic_Gate"]);
    }
    const [v]=(await replay(records(minion),"Necromancer")).variants;
    assert.deepEqual(Object.keys(v.paragon),["Paragon_Necro_03"]);
    assert.equal(v.paragon.Paragon_Necro_03.data.length,16);
});
test("Mobalytics does not execute embedded script or import suggested guides",async()=>{
    const ctx={url,data,doc:{querySelectorAll:()=>[{textContent:'window.__PRELOADED_STATE__=alert(1);'}]}};
    ctx.catalog=load("web_catalog")(ctx);
    await assert.rejects(read(ctx),/公开构筑/);
});
test("Mobalytics uses the slot, explicit affixes and the class's own expertise keys",async()=>{
    const slot=(gameSlotSlug,type,title,modifiers)=>({gameSlotSlug,gameEntity:{type,title,modifiers}});
    const r=await replay([{id:"10",assignedSkills:{expertise:[{slug:"polearm"}]},genericBuilder:{slots:[
        slot("bludgeoning-weapon","aspects","Aspect of Channeling",{
            gearStats:[{id:"weapon-damage"},{id:"strength"},{id:"physical-damage-multiplier"}],
            socketStats:[{type:"gems",slug:"skull"}]}),
        slot("dual-wield-weapon-1","aspects","Crushing Aspect",{
            gearStats:[{id:"weapon-damage"},{id:"strength"}],
            horadricStats:[{id:"berserkers-crucible-elite-damage"}]}),
        slot("gloves","uniqueItems","Gohr's Devastating Grips",{gearStats:[{id:"ranks-to-whirlwind"}]}),
        slot("ring-2","uniqueItems","Stone of Jordan",{gearStats:[{id:"ranks-to-all-skills"}]}),
        slot("season-12-charm-1","charms","Linta of the Crucible",{
            charmStats:[{id:"ranks-to-martial-skills"},{id:"physical-resistance"}]}),
        slot("season-12-seal","seals","Seal of the Diamond Mind",{sealStats:[{id:"critical-strike-damage"}]}),
        slot("season-10-chaos-perk-3","chaosPerks","Accelerating Chaos",null)
    ]}},{id:"11",assignedSkills:{expertise:[{slug:"unknown"}]}}]);
    const [v,b]=r.variants;
    assert.deepEqual(v.expertise,["Barbarian_WeaponExpertise_2HPolearm"]);
    assert.deepEqual(b.expertise,[]);
    assert.equal(v.gear[5].itemType,"Mace2H");
    assert.deepEqual(v.gear[5].mods.map(x=>x.name),["X2_Slow_Weapon_Damage_2HMace","X2_CoreStat_Strength_Greater","X2_DamageType_Physical"]);
    assert.deepEqual(v.gear[5].sockets,[]);
    assert.deepEqual(v.gear[5].gemTypes,["Skull"]);
    assert.equal(v.raw.genericBuilder.slots[0].gameEntity.modifiers.socketStats[0].slug,"skull");
    assert.ok(!v.gear[6].itemType);
    assert.deepEqual(v.gear[6].itemTypes,["Axe","Axe_Berserker_Axe","Flail","Mace","Sword","Sword_Phase_Blade"]);
    assert.deepEqual(v.gear[6].mods,[{family:2736495953,candidates:[
        "X2_Fast_Weapon_Damage_1HAxe","X2_Fast_Weapon_Damage_1HMace","X2_Fast_Weapon_Damage_1HSword","X2_VeryFast_Weapon_Damage_1HFlail"
    ]},{name:"X2_CoreStat_Strength_Greater"}]);
    assert.equal(v.gear[6].horadric.key,"Talisman_SealAffix_Set_Barbarian_02_BerserkDamage");
    assert.equal(v.gear[2].mods[0].name,"S04_SkillRankBonus_Barb_Core_Whirlwind");
    assert.equal(v.gear[10].mods[0].name,"X2_SkillRankBonus_AllSkills");
    assert.equal(v.charms[0].mods[0].name,"Talisman_SealAffix_Normal_CritDamage");
    assert.deepEqual(v.charms[1].mods.map(x=>x.name),["Talisman_Charm_SkillRankBonus_Barb_Category_DualWield","Talisman_Charm_Resistance_Single_Physical"]);
    assert.ok(!r.issues.includes("装备部位未匹配或重复"));
    assert.ok(r.issues.includes("职业专精未匹配"));
});
test("Mobalytics keeps a generic seal unbound even with six occupied sockets",async()=>{
    const seal={gameSlotSlug:"season-12-seal",gameEntity:{slug:"new-seal",type:"seals",title:"Seal",
        entity:{__typename:"D4Seal",title:"Seal",rarity:"Legendary"},modifiers:{sealStats:[{id:"critical-strike-damage"}]}}};
    const charms=["Phoba of Sescheron's Fury","Mlor of Sescheron's Fury","Linta of Sescheron's Fury",
        "Fer of Sescheron's Fury","Berú of Sescheron's Fury","Tuskhelm of Joritz the Mighty"].map((title,i)=>({
        gameSlotSlug:"season-12-charm-"+(i+1),gameEntity:{type:"charms",title,slug:title.toLowerCase().replaceAll(" ","-")}
    }));
    const {variants:[full,ambiguous]}=await replay([{id:"1",genericBuilder:{slots:[seal,...charms]}},
        {id:"2",genericBuilder:{slots:[...charms.slice(0,5),charms[0],seal]}}]);
    assert.equal(full.charms[0].key,undefined);
    assert.equal(full.charms[0].itemQuality,"Legendary");
    assert.deepEqual(full.charms[0].mods,[{name:"Talisman_SealAffix_Normal_CritDamage"}]);
    assert.equal(ambiguous.charms[0].key,undefined);
    assert.equal(ambiguous.raw.genericBuilder.slots.at(-1).gameEntity.slug,"new-seal");
});
test("S16 Whirlwind skips a named empty link but keeps real class choices",async()=>{
    const shell={id:"6bf750da-8032-401d-b0a7-4d0cf223918d",name:"ENDGAME PLANNER",genericBuilder:{slots:null},
        assignedSkills:{skills:null,boons:["DEER","EAGLE","WOLF","SNAKE"].map(type=>({type,value:null}))}};
    const chosen={id:"main",assignedSkills:{expertise:[{slug:"polearm"}]}};
    const result=await replay([chosen,shell],"Barbarian");
    assert.deepEqual(result.variants.map(v=>v.variantId),["main"]);
});

test("S16 no-variant-id distinguishes a blank scaffold from an independent war plan",async()=>{
    const empty={id:"no-variant-id",genericBuilder:{slots:null},skillTree:null,warPlan:null};
    const selected={id:"6",assignedSkills:{skills:[{position:1,skill:{slug:"ball-lightning"}}]}};
    const sorc=await replay([empty,selected],"Sorcerer");
    assert.deepEqual(sorc.variants.map(v=>v.variantId),["6"]);
    assert.equal(sorc.variants[0].raw.lootFilter,"filter");
    const warPlan={warplanTrees:[
        {warplanTree:{slug:"war-plan-tactics"},warplanNodes:[{slug:"war-plan-tactics-lair-bosses"},{slug:"activity-key-rewards"}]},
        {warplanTree:{slug:"tyraels-boons"},warplanNodes:[{slug:"curious-addition"}]}]};
    const skill={slug:"summon-laalish",name:"Summon Laalish",classSlug:"warlock",section:{id:"warlock-greater-demons"},maxRank:0};
    const result=await replay([{...empty,warPlan},{id:"10",assignedSkills:{skills:[
        {position:6,skill},{position:1,skill:{...skill,classSlug:"sorcerer"}}]}}],"Warlock");
    const [active,plan]=result.variants;
    assert.equal(active.equipSkills[5].key,"warlock_command_laalish");
    assert.equal(active.equipSkills[0],null);
    assert.deepEqual(active.warplan,{});
    assert.equal(plan.variantId,"no-variant-id");
    assert.deepEqual(plan.warplan,{Warplans_General:{750:1,756:1},Warplans_Seasonal_General:{839:1}});
    assert.equal(plan.raw.name,undefined);
});
test("S16 Reinforced uses the Sorcerer glyph label and the English crowd control trigger",async()=>{
    const steps=["molotov","scorched-earth","snipe","ambusher","ground-slam","raheirs-aegis","bastion","inspiration"]
        .map(slug=>({actionType:"ACTIVATE",skill:{slug}}));
    const result=await replay([{id:"7",mercenary:{primaryMercenary:{slug:"subo-the-bounty-hunter"},
        reinforcementMercenary:{slug:"raheir-the-shieldbearer"},skill:{slug:"bastion"},skillTree:steps,
        opportunity:{opportunity:{slug:"cast-when-the-player-is-hit-with-a-control-impairing-effect"},skill:null}},
        paragon:{boards:[{board:{slug:"sorcerer-starter-board"},x:0,y:0,rotation:0,glyph:{slug:"sorcerer-reinforced"}}]}}
    ],"Sorcerer");
    const [v]=result.variants;
    assert.equal(data.en.glyphsByClass.Druid.ParagonGlyph_012,"Protector");
    assert.deepEqual(Object.values(v.paragon.Paragon_Sorc_00.glyph),["ParagonGlyph_012"]);
    assert.equal(v.mercenary.opportunity,"Opportunity_Cast_When_Player_Is_Crowd_Controlled");
    assert.equal(Object.keys(v.mercenary.spentMap).length,5);
    assert.equal(v.raw.mercenary.skillTree.length,8);
    assert.deepEqual(result.issues,[]);
});
for(const [char,file,count] of [
    ["Sorcerer","d0a7bdb83ae49e001d3d19501b87",3],["Warlock","613096f098540c2f8e3f0fd19213",5],
    ["Rogue","32506609d1392e43a0204478ff44",3],["Druid","4543a2fc5f4f129325225b59d7e2",4]
]) {
    const path=join(__dirname,"../../.local/s16-latest/mo_"+file+".json");
    test("S16 local public replay "+char,{skip:!existsSync(path)},async()=>{
        const input=JSON.parse(readFileSync(path,"utf8"));
        const r=await replay(input.variants.map(v=>v.source.raw),char);
        assert.equal(r.variants.length,count+(char==="Warlock"?1:0));
        for(const v of r.variants.slice(0,count)) {
            assert.equal(v.equipSkills.filter(Boolean).length,6);
            assert.equal(Object.keys(v.paragon).length,5);
            if(char!=="Druid") assert.equal(v.skillOrder.length,v.raw.skillTree.skills.length);
            if(char==="Rogue") assert.equal(Object.values(v.paragon).filter(b=>b.parent).length,4);
        }
        assert.ok(!r.issues.some(x=>/技能栏|佣兵技能节点|战争计划分支|巅峰盘名称|雕文标识/.test(x)));
    });
}
const live=join(__dirname,"../../.local/live-platforms/mo_36fbbf4cf0b7ef814f16043f0f60.json");
test("Mobalytics replays all four public Whirlwind variants from local raw records",{skip:!existsSync(live)},async()=>{
    const input=JSON.parse(readFileSync(live,"utf8"));
    const {variants}=await replay(input.variants.map(v=>v.source.raw));
    assert.deepEqual(variants.map(v=>v.variantId),["5","1","10","9"]);
    for(const v of variants) {
        assert.equal(Object.keys(v.gear).length,12);
        assert.equal(Object.values(v.gear).flatMap(g=>g.mods).length,60);
        assert.equal(Object.values(v.gear).flatMap(g=>g.mods).filter(m=>m.name).length,v.variantId==="5"?59:60);
        const gemSlugs=v.raw.genericBuilder.slots.flatMap(s=>s.gameEntity?.modifiers?.socketStats||[])
            .filter(s=>s?.type==="gems").map(s=>s.slug);
        assert.deepEqual(Object.values(v.gear).flatMap(g=>g.gemTypes||[]).filter(Boolean)
            .map(x=>x.toLowerCase()).sort(),gemSlugs.sort());
        assert.equal(v.charms.filter(Boolean).length,7);
        if(["1","10"].includes(v.variantId)) assert.equal(v.charms[0].key,undefined);
        assert.equal(v.skillOrder.length,83);
        assert.equal(v.equipSkills.filter(Boolean).length,6);
        assert.equal(v.expertise.length,1);
        assert.equal(Object.values(v.paragon).filter(b=>b.parent).length,4);
        assert.equal(Object.values(v.warplan).flatMap(t=>Object.values(t)).reduce((a,b)=>a+b,0),49);
        assert.equal(v.raw.mercenary.opportunity.skill.slug,"whirlwind");
    }
    assert.equal(variants.flatMap(v=>Object.values(v.gear)).filter(g=>!g.itemType&&g.itemTypes?.length>1).length,7);
});

test('Mobalytics never infers quality or chooses between conflicting masterwork flags',async()=>{
    const [v]=(await replay([{id:5,genericBuilder:{slots:[
        {gameSlotSlug:'chest-armor',gameEntity:{type:'aspects',title:"Juggernaut's Aspect",
            modifiers:{gearStats:[{id:'strength',isMasterwork:true}],
                temperingStats:[{id:'worldly-endurance-armor',isGreater:true,isMasterwork:true}]}}}]}}])).variants;
    assert.equal(v.gear[1].quality,undefined);
    assert.equal(v.gear[1].mods.length,2);
    assert.ok(v.gear[1].mods.every(m=>m.critLevel===undefined));
    assert.equal(v.gear[1].mods[1].greater,true);
});
