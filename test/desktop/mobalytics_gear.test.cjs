const test=require("node:test");
const assert=require("node:assert/strict");
const {readFileSync}=require("node:fs");
const {gunzipSync}=require("node:zlib");
const {runInNewContext}=require("node:vm");
const data=JSON.parse(gunzipSync(readFileSync(require.resolve("../../data/import-catalog.json.gz"))));
const load=id=>runInNewContext(readFileSync(require.resolve("../../src/desktop/web/import/"+id+".js"),"utf8"));
const adapter=load("mobalytics"),catalog=load("web_catalog");

async function talismans(char,rows) {
    const slots=rows.map(([title,...stats],i)=>{
        const seal=i===0;
        return {gameSlotSlug:seal?"season-12-seal":"season-12-charm-"+i,
            gameEntity:{type:seal?"seals":"charms",title,slug:seal?"new-seal":title,
                entity:seal?{__typename:"D4Seal",rarity:"Legendary"}:{__typename:"D4Charm"},
                modifiers:{[seal?"sealStats":"charmStats"]:stats.map(id=>({id}))}}};
    });
    const values=[{id:"test",genericBuilder:{slots}}];
    const document={tags:{data:[{groupSlug:"class",name:char}]},data:{name:"S16",buildVariants:{values}}};
    const state={userGeneratedDocumentBySlug:{data:document}};
    const ctx={data,doc:{querySelectorAll:()=>[{textContent:"window.__PRELOADED_STATE__="+JSON.stringify(state)}]}};
    ctx.catalog=catalog(ctx);
    return JSON.parse(JSON.stringify((await adapter(ctx)).variants[0].charms));
}

test("S16 skill tag aliases require real 74542 class-specific charm affixes",async()=>{
    const [seal,charm,torch]=await talismans("Sorcerer",[
        ["Seal","damage","1-charm-slot","shock-skill-damage"],
        ["Fer of the Threefold","ranks-to-lightning-skills","ranks-to-fire-skills","ranks-to-trap-skills"],
        ["Hellfire Torch","1-set-count-to-tal-rashas-threefold-way"]
    ]);
    assert.equal(seal.key,undefined);
    assert.deepEqual(seal.mods.map(x=>x.name),["Talisman_SealAffix_AdditionalCharmSlot","Talisman_SealAffix_Set_Sorcerer_03_ShockSkillDamage"]);
    assert.equal(charm.mods.length,2);
    for(const [i,tag] of ["Skill_Lightning","Skill_Fire"].entries()){
        const row=data.talisman.affixes.charm.find(r=>r.key===charm.mods[i].name);
        assert.ok(data.skills.some(s=>s.char==="Sorcerer"&&s.tagNames?.[tag]));
        const param=Array.from(tag.toLowerCase()).reduce((n,c)=>(n*33+c.charCodeAt(0))|0,0);
        assert.ok(row.attributes.some(a=>a.id===1159&&a.param===param));
    }
    assert.deepEqual(torch.mods,[{name:"HellfireTorch_Sorc_04"}]);
});

test("S16 rejects cross-class seals and ambiguous charm identities",async()=>{
    const [seal,fer,mlor,phoba,known]=await talismans("Spiritborn",[
        ["Seal","eagle-damage","vulnerable-damage-multiplier-sealaffix-set-rogue-03-vulnerabledamage"],
        ["Fer"],["Mlor"],["Phoba of Practiced Technique","movement-speed"],
        ["Mlor of Kwatli's Grace","physical-resistance","all-stats"]
    ]);
    assert.deepEqual(seal.mods,[{name:"Talisman_SealAffix_Set_Spiritborn_04_EagleDamage"}]);
    assert.deepEqual([fer,mlor],[null,null]);
    assert.deepEqual(phoba,{type:"Charm",name:"Phoba of Practiced Technique",itemQuality:"Set",
        mods:[{name:"Talisman_Charm_Movement_Speed"}]});
    assert.deepEqual(known.mods.map(x=>x.name),["Talisman_Charm_Resistance_Single_Physical","Talisman_Charm_CoreStats_All"]);
});

test("S16 Rogue Hellfire Torch retains the charm-specific set count and never borrows a gear IQM",async()=>{
    const [,legacy,alchemy,spellbound]=await talismans("Rogue",[
        ["Seal"],["Hellfire Torch","1-set-count-to-legacy-of-the-sightless"],
        ["Hellfire Torch","1-set-count-to-applied-alchemy"],
        ["Fer of Spellbound Steel","imbuements-skill-damage","poison-resistance"]
    ]);
    assert.deepEqual(legacy.mods,[{name:"HellfireTorch_Rogue_05"}]);
    assert.deepEqual(alchemy.mods,[{name:"HellfireTorch_Rogue_03"}]);
    assert.deepEqual(spellbound.mods,[{name:"Talisman_Charm_Resistance_Single_Poison"}]);
});

// Reduced S16 genericBuilder records. A variant can carry just one item.
async function gear(char,rows) {
    const values=rows.map(([gameSlotSlug,implicit=[],stats=[],temper=[],effect],i)=>({
        id:String(i),genericBuilder:{slots:[{gameSlotSlug,gameEntity:{type:"aspects",
            modifiers:{implicitStats:implicit.map(id=>({id})),gearStats:stats.map(id=>({id})),
                temperingStats:temper.map(id=>({id})),horadricStats:effect?[{id:effect}]:null}}}]}
    }));
    const document={tags:{data:[{groupSlug:"class",name:char}]},data:{name:"S16",buildVariants:{values}}};
    const state={userGeneratedDocumentBySlug:{data:document}};
    const ctx={data,doc:{querySelectorAll:()=>[{textContent:"window.__PRELOADED_STATE__="+JSON.stringify(state)}]}};
    ctx.catalog=catalog(ctx);
    const b=await adapter(ctx);
    return JSON.parse(JSON.stringify(b.variants.map(v=>Object.values(v.gear)[0])));
}

test("S16 unranked manuals and untyped weapons expose candidates without selecting a roll",async()=>{
    const aura="aura-innovation-arbiter-duration";
    const poison="elemental-surge-night-lucky-hit-up-to-a-40-chance-to-deal-x-poison-damage";
    const [boots,wrongSlot]=await gear("Paladin",[["boots",[],[],[aura]],["ring-1",[],[],[aura]]]);
    const [axe]=await gear("Druid",[["weapon",["2h-axe-100-damage-over-time"],[],[poison]]]);
    const [legs,weapon]=await gear("Rogue",[["pants",[],["barrier-generation"],[aura]],["ranged-weapon",[],["barrier-generation"]]]);
    assert.deepEqual(boots.mods,[{tempered:true,candidates:[2485221,2485224,2485227].map(id=>data.sno[id])}]);
    assert.deepEqual(axe.mods,[{tempered:true,candidates:[1938955,1940099,1936580].map(id=>data.sno[id])}]);
    assert.deepEqual(wrongSlot.mods,[]);
    assert.deepEqual(legs.mods,[{name:"S11_BarrierGeneration"}]);
    assert.deepEqual(weapon.mods,[]);
    const [focus]=await gear("Warlock",[["offhand",[],["weapon-damage"]]]);
    assert.equal(focus.mods[0].family,2736495953);
    assert.equal(focus.mods[0].name,undefined);
    assert.ok(focus.mods[0].candidates.includes("X2_VeryFast_Weapon_Damage_1HFocus"));
});

test("S16 weapon names and client Weapon_Damage_Min identify the correct row",async()=>{
    assert.equal(data.build,74542);
    const [bow,cross,sword,dagger,unknown,conflict,wrongSlot]=await gear("Rogue",[
        ["ranged-weapon",["bow-100-critical-strike-damage"]],
        ["ranged-weapon",["crossbow-100-vulnerable-damage"]],
        ["dual-wield-weapon-1",["1h-sword-50-critical-strike-damage"],["weapon-damage-min"]],
        ["dual-wield-weapon-2",["dagger-50-damage-to-close-enemies"],["weapon-damage-min"]],
        ["ranged-weapon",["critical-strike-damage"]],
        ["ranged-weapon",["bow-100-critical-strike-damage","crossbow-100-vulnerable-damage"]],
        ["ranged-weapon",["1h-sword-50-critical-strike-damage"]]
    ]);
    assert.deepEqual([bow,cross,sword,dagger].map(x=>x.itemType),["Bow","Crossbow2H","Sword","Dagger"]);
    assert.equal(sword.mods[0].name,"X2_Fast_Weapon_Damage_1HSword");
    assert.equal(dagger.mods[0].name,"X2_VeryFast_Weapon_Damage_1HDagger");
    for(const x of [unknown,conflict,wrongSlot]) assert.ok(!x.itemType);
});

test("74542 labels distinguish gear, duplicate manuals, set effects and missing weapon type",async()=>{
    const [staff,unknown,wand]=await gear("Sorcerer",[
        ["weapon",["staff-100-damage-over-time"],["life-on-hit"],["natural-finesse-damage"],"habacalvas-cauldron-life-on-hit"],
        ["weapon",[],["life-on-hit","intelligence"]],
        ["weapon",["wand-50-vulnerable-damage"],["life-on-hit"]]
    ]);
    assert.equal(staff.mods[0].name,"X2_LifePerHit_2H");
    assert.equal(staff.mods[1].name,"Tempered_Damage_Generic_All_Tier3");
    assert.equal(staff.horadric.key,"Talisman_SealAffix_Set_Sorcerer_01_LifeOnHit");
    assert.equal(wand.mods[0].name,"X2_LifePerHit_Greater");
    assert.ok(!unknown.itemType);
    assert.equal(unknown.mods[0].family,3124192855);
    assert.deepEqual(unknown.mods[0].candidates,["X2_LifePerHit_Greater","X2_LifePerHit_2H"]);
    assert.equal(unknown.mods[0].name,undefined);
    assert.deepEqual(unknown.mods[1],{name:"X2_CoreStat_Intelligence_Greater"});
    const [helm,boots,gloves]=await gear("Rogue",[
        ["helm",[],["ranks-to-imbuements-skills"],[],"legacy-of-the-sightless-maximum-life"],
        ["boots",[],["attacks-reduce-evades-cooldown","primary-core-stat"]],
        ["gloves",[],[],["trap-expertise-traps-arm-x-seconds-faster"]]
    ]);
    assert.equal(helm.mods[0].name,"S04_SkillRankBonus_Rogue_Category_Imbuements");
    assert.equal(helm.horadric.key,"Talisman_SealAffix_Set_Rogue_05_MaximimLife");
    assert.deepEqual(boots.mods.map(x=>x.name),["X2_Evade_Attack_Reset","S04_CoreStat_Dexterity"]);
    assert.equal(gloves.mods[0].name,"Tempered_ClassMechanic_Rogue_TrapArmTime_Tier3");
});
