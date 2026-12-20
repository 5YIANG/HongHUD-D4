const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');
const vm = require('node:vm');
const {webcrypto} = require('node:crypto');
const root = path.resolve(__dirname,'../..');
const data = JSON.parse(zlib.gunzipSync(fs.readFileSync(path.join(root,'data/import-catalog.json.gz'))));
const adapter = vm.runInThisContext(fs.readFileSync(path.join(root,'src/desktop/web/import/d4builds.js'),'utf8'));
const uuid='2c273831-6609-4414-8486-6da72c903e83';
const slug='whirlwind-barbarian-leveling';
const url='https://d4builds.gg/builds/'+slug+'/?var=1';
function firestore(v) {
    if (Array.isArray(v)) return {arrayValue:{values:v.map(firestore)}};
    if (v===null) return {nullValue:null};
    if (typeof v==='object') return {mapValue:{fields:Object.fromEntries(Object.entries(v).map(([k,x])=>[k,firestore(x)]))}};
    if (typeof v==='number') return {integerValue:String(v)};
    return typeof v==='boolean'?{booleanValue:v}:{stringValue:v};
}
const skillRows=Array.from({length:270},(_,i)=>({id:i+1,type:'connector',total_rank:0}));
Object.assign(skillRows[57],{name:'Whirlwind',type:'skill',total_rank:15,pre_req:[46]});
skillRows[58].pre_req=[58];
Object.assign(skillRows[60],{name:'Cost Damage Bonus',type:'skill',total_rank:1,pre_req:[59]});
const skillTree='0'.repeat(57)+'f001'+'0'.repeat(209);
const warRows=['Category 1','Corrupted Roots','Roots of Power','Headrotten Feast','Tree of Plenty','Fortune or Famine',
    'Simple Gifts','Wisdom of Whispers','Material Wealth','Grim Mysteries','Chaotic Favor','Resplendent Favor',
    'Grim Retribution','Colossal Foe','Malignant Invasion'].map((name,i)=>({id:i+1,name,type:i?'skill':'category',total_rank:1}));
function mock(record,trees={},skills=skillRows) {
    return async(address,opts)=>{
        assert.equal(opts.credentials,'omit');
        assert.equal(opts.redirect,'error');
        if (address==='https://d4builds.gg/page-data/builds/'+slug+'/page-data.json')
            return Response.json({result:{pageContext:{seoId:uuid}}});
        if (address==='https://firestore.googleapis.com/v1/projects/d4builds-a3254/databases/(default)/documents/builds/'+uuid)
            return Response.json({...firestore(record).mapValue,updateTime:'2026-12-19T00:00:00Z'});
        if (address==='https://d4builds.gg/data/skill-trees-ptr.json') return Response.json({Barbarian:skills});
        if (address==='https://d4builds.gg/data/skilltree-whispers-ptr.json') return Response.json(warRows);
        for (const [file,rows] of Object.entries(trees)) {
            if (address==='https://d4builds.gg/data/skilltree-'+file+'-ptr.json') return Response.json(rows);
        }
        throw Error('unexpected URL '+address);
    };
}
test('S16 Minion Necromancer enters Scent of Death from Frailty before returning to Wither',async()=>{
    // Gate-adjacent tiles in source order, shortened from minion-necromancer-endgame.
    const boards=[
        ['Starting Board',0,0,0],['Wither',0,1,0],['Cult Leader',1,1,270],
        ['Frailty',1,2,270],['Scent of Death',0,2,90]
    ].map(([name,x,y,rotation])=>({name,x,y,rotation}));
    const selectedTiles=['startingboard_r2c11','wither_r20c11','wither_r11c20','cultleader_r2c11',
        'cultleader_r11c20','frailty_r11c2','frailty_r2c11','scentofdeath_r2c11',
        'scentofdeath_r11c20','wither_r2c11'];
    const run=async()=>adapter({url,data,fetch:mock({class:'Necromancer',season:16,paragon:{boards,selectedTiles}})});
    const build=await run();
    assert.equal(build.variants[0].paragon.Paragon_Necro_04.parent,'Paragon_Necro_10');
    selectedTiles.splice(7,0,'unknown_r2c11');
    const ambiguous=await run();
    assert.equal(ambiguous.variants[0].paragon.Paragon_Necro_04.parent,undefined);
    assert.ok(ambiguous.issues.some(x=>x.includes('巅峰盘接门未确认')));
});
test('D4Builds slug and zero-based variants preserve author choices without notes',async()=>{
    const raw={class:'Barbarian',season:16,name:'Whirlwind',variantName:'Leveling',owner:'private',notes:'text',skillTree,
        levelingOrder:[...Array(15).fill('Whirlwind'),'Cost Damage Bonus Whirlwind'],skills:['Whirlwind',null],
        expertise:'2h Axe',gear:{Helm:"Juggernaut's Aspect"},newStats:{Helm:['Strength']},
        greaterAffixes:{Helm:[1]},masterworking:{Helm:[1]},newGems:{Helm:['Cir',null]},
        warplans:{Whispers:'00001101001111'},paragon:{boards:[{name:'Starting Board',x:0,y:0,rotation:0},
            {name:'Blood Rage',x:0,y:1,rotation:450}],selectedTiles:['startingboard_r15c11','startingboard_r2c11','bloodrage_r11c20']},
        variants:[{variantName:'Endgame',skillTree:'0',skills:[],gear:{Helm:'Unknown'}}]};
    const result=await adapter({url,fetch:mock(raw),data});
    assert.deepEqual(result.variants.map(v=>v.variantId),['0','1']);
    const [a,b]=result.variants;
    assert.equal(a.raw.notes,undefined);
    assert.equal(a.raw.owner,undefined);
    assert.equal(a.raw.variants,undefined);
    assert.deepEqual(a.raw.newGems.Helm,['Cir',null]);
    assert.equal(a.skill[206435],15);
    assert.equal(a.skillOrder.length,16);
    assert.equal(a.equipSkills[0].key,'barbarian_whirlwind');
    assert.deepEqual(a.equipSkills[0].mods,['Cost Damage Bonus']);
    assert.deepEqual(a.expertise,['Barbarian_WeaponExpertise_2HAxe']);
    assert.equal(a.gear[0].key,'Affix_legendary_generic_117');
    assert.deepEqual(a.gear[0].mods,[{name:'S04_CoreStat_Strength',greater:true,critLevel:1}]);
    assert.equal(a.gear[0].sockets[0].key,'Rune_Condition_CastRepeatSkill');
    assert.equal(a.paragon.Paragon_Barb_02.rotate,1);
    assert.equal(a.paragon.Paragon_Barb_02.parent,'Paragon_Barb_00');
    assert.ok(a.paragon.Paragon_Barb_00.data.includes('14_10_StartNodeBarb'));
    assert.deepEqual(a.warplan.Warplans_Whispers,{549:1,705:1,728:1,736:1,551:1,562:1,692:1});
    assert.deepEqual(b.skill,{});
    assert.deepEqual(b.gear,{});
    assert.ok(result.issues.some(s=>s.includes('Unknown')));
});
test('D4Builds reads trimmed skill strings by explicit IDs across sparse tables',async()=>{
    const raw={class:'Barbarian',season:16,skillTree:skillTree.slice(0,61)};
    const sparse=skillRows.filter(row=>row.id!==18);
    const {variants:[v]}=await adapter({url,fetch:mock(raw,{},sparse),data});
    assert.equal(v.skill[206435],15);
    assert.equal(Object.values(v.skill).reduce((a,b)=>a+b,0),16);
    const invalid={...raw,skillTree:'0'.repeat(17)+'1'};
    const {variants:[empty],issues}=await adapter({url,fetch:mock(invalid,{},sparse),data});
    assert.deepEqual(empty.skill,{});
    assert.ok(issues.some(x=>x.includes('节点等级异常')));
});
test('D4Builds S16 retains obsolete and excessive warplan choices without substituting client powers',async()=>{
    const warplans={'War Plan Tactics':'00003000000003303',Undercity:'000001111111'};
    const rows=(names,total_rank)=>names.map((name,i)=>({id:i+1,name,total_rank,type:'skill'}));
    const trees={
        tactics:rows(['Category 1','Connector 2','Talisman Rewards','Horadric Cube Rewards','Activity Key Rewards',
            'Gold Rewards','Gem Rewards','Salvage Rewards','Rune Rewards','Jewelry Rewards','Armor Rewards',
            'Weapon Rewards','Connector 13','Helltide','Greater Helltide','Infernal Hordes','Lair Bosses',
            'Undercity','The Pit','Nightmare Dungeons','Escalation Dungeons'],3),
        undercity:rows(['Category 1','Endless Swarm','Unfortunate Souls','Gutter Filth','Trials and Tributes',
            'Finely Tuned','Bauble Day','Idols of War','Jade Epiphany','Last Gasp','Initiative','Pathfinder'],1)
    };
    const raw={class:'Barbarian',season:16,warplans};
    const {variants:[v],issues}=await adapter({url,fetch:mock(raw,trees),data});
    assert.deepEqual(v.raw.warplans,warplans);
    assert.deepEqual(v.warplan.Warplans_General,{562:3,750:3,756:3});
    assert.deepEqual(v.warplan.Warplans_Undercity,{549:1,551:1,563:1,688:1,690:1,712:1});
    assert.ok(issues.some(x=>x.includes('Greater Helltide (3/1)')));
    assert.ok(issues.some(x=>x.includes('Pathfinder')));
});
test('D4Builds reinforcement requires a verified Power or matching trigger description',async()=>{
    const raw={class:'Barbarian',season:16,mercenary2:'Subo',reinforcement2:'Raheir',mercenarySkill2:'Provoke'};
    for (const [trigger,group,expected] of [['Whirlwind',29,'Barbarian_Whirlwind'],['Whirlwind',73],['Unknown',29],
        ['Skill Cast',29,'Opportunity_Cast_When_Available'],['Injured',29,'Opportunity_Cast_When_Health_Low'],
        ['Control Impaired',29,'Opportunity_Cast_When_Player_Is_Crowd_Controlled']]) {
        const {variants:[v],issues}=await adapter({url,fetch:mock({...raw,mercenaryOpportunity2:trigger}),
            data:{...data,group:{206435:group}}});
        assert.equal(v.mercenary.opportunity,expected);
        assert.equal(v.raw.mercenaryOpportunity2,trigger);
        assert.equal(issues.some(x=>x.includes('佣兵触发')),expected===undefined);
    }
});
test('D4Builds Subo reads id minus one, skipping the default perk',async()=>{
    const mercenary2='Subo, The Drunken Archer';
    const names=['Seeker','Wire Trap','Molotov','Piercing Arrows','Ready At Hand','Scorched Earth',
        'Share a Drink','Cover Fire','Trip Mines','Snipe','Explosive Charge','Pin Cushion','Opening Fire'];
    const raw={class:'Sorcerer',season:16,mercenary2,mercenarySkillTree2:'101000100001'.padEnd(76,'0'),
        mercenarySkillTreeFiltered2:names.map((name,id)=>({name,id,mercenary:mercenary2,total_rank:1,active_rank:id?0:1}))};
    const {variants:[v]}=await adapter({url,fetch:mock(raw),data});
    assert.deepEqual(v.mercenary.spentMap,{NPC_Mercenary_BountyHunter_ConcussiveTrap:1,
        NPC_Mercenary_BountyHunter_passiveA1:1,NPC_Mercenary_BountyHunter_Volley:1,NPC_Mercenary_BountyHunter_passiveA4:1});
});
test('D4Builds unranked gems preserve socket order without fabricating item levels',async()=>{
    const raw={class:'Barbarian',season:16,gear:{Helm:"Juggernaut's Aspect"}};
    for (const [gems,types] of [[['Topaz',null],['Topaz',null]], [['Cir','Ruby'],[null,'Ruby']],
        [['Unverified','Emerald'],[null,'Emerald']]]) {
        const {variants:[v],issues}=await adapter({url,fetch:mock({...raw,newGems:{Helm:gems}}),data});
        assert.deepEqual(v.gear[0].gemTypes,types);
        assert.deepEqual(v.gear[0].sockets.map(x=>x?.type??null),gems.includes('Cir')?['rune',null]:[]);
        assert.equal(issues.some(x=>x.includes('插入物')),gems.includes('Unverified'));
    }
});
test('D4Builds rejects foreign hosts and malformed Firestore results',async()=>{
    await assert.rejects(adapter({url:'https://d4builds.gg.example/builds/test/',data}),/链接无效/);
    await assert.rejects(adapter({url:'https://d4builds.gg/builds/'+uuid+'/',data,fetch:async()=>Response.json({})}),/未返回/);
});
test('D4Builds real S16 documents and public encoded tables',{skip:!process.env.D4BUILDS_LIVE}, async()=>{
    const projectSource=fs.readFileSync(path.join(root,'src/desktop/web/read_build.js'),'utf8');
    for (const [slug,points] of [['whirlwind-barbarian-leveling',[66]],['ball-lightning-sorcerer-endgame',[83,83,83]],
        ['flay-barbarian-endgame',[83]],['evade-spiritborn-endgame',[80]],['umbral-chains-warlock-endgame',[83,83]],
        ['blessed-shield-paladin-endgame',[83]]]) {
        const url='https://d4builds.gg/builds/'+slug+'/';
        const b=await adapter({url,data,fetch});
        assert.deepEqual(b.variants.map(v=>Object.values(v.skill).reduce((a,b)=>a+b,0)),points);
        for (const v of b.variants) {
            assert.equal(Object.keys(v.paragon).length,5);
            assert.equal(Object.values(v.paragon).filter(p=>p.parent).length,4);
            assert.equal(Object.keys(v.warplan).length,b.char==='Paladin'?7:9);
            assert.ok(Object.keys(v.gear).length>=(b.char==='Spiritborn'?9:10));
            if (slug==='flay-barbarian-endgame') assert.deepEqual(v.expertise,['Barbarian_WeaponExpertise_2HPolearm']);
            if (b.char==='Spiritborn') assert.deepEqual(v.expertise,['eagle_sun','eagle_moon']);
            if (b.char==='Warlock') {
                assert.deepEqual(v.expertise,['Warlock_ClassMechanic_Ritualist','Warlock_ClassMechanic_Ritualist_A']);
                assert.equal(v.equipSkills.filter(Boolean).length,6);
                if (v.variantId==='0') assert.equal(v.mercenary.spentMap.NPC_Mercenary_ShieldBearer_Bastion,1);
                assert.equal(v.charms.filter(Boolean).length,v.variantId==='0'?7:6);
            }
            if (b.char==='Sorcerer' && v.raw.newStats?.Weapon?.includes('Wand'))
                assert.equal(v.gear[5].itemType,'Wand');
            if (b.char==='Sorcerer') {
                assert.deepEqual(v.gear[5].gemTypes,['Topaz',null]);
                assert.deepEqual(v.gear[9].gemTypes,['Ruby']);
                assert.equal(v.mercenary.opportunity,'Opportunity_Cast_When_Available');
                assert.ok(v.gear[4].mods.some(m=>m.name==='S04_SkillRankBonus_Sorc_Special_BallLightning'));
                assert.equal(v.gear[2].horadric.key,'Talisman_SealAffix_Set_Sorcerer_04_PlusManaWhenCastingMasterySkill');
                assert.equal(v.charms[0].key,v.raw.seal.value.includes('+1 Charm Slot')?undefined:'Talisman_Seal_MythicUnique_03');
            }
            if (v.raw.mercenary2) assert.equal(Object.keys(v.mercenary.spentMap).length,4);
        }
        let output;
        const project=vm.runInNewContext(projectSource,{TextEncoder,crypto:webcrypto,
            window:{ipc:{postMessage:msg=>{output=JSON.parse(msg);}}}});
        await project('sample',require('../../src/shared/catalog.json'),false,{data,build:b,platform:'D4Builds',url});
        assert.ok(output?.build,output?.error);
        assert.deepEqual(output.build.variants.map(v=>v.totalPoints),points);
        assert.ok(output.build.variants.every(v=>v.paragonTopologyComplete));
    }
});

test('D4Builds retains null positions and only promotes a single explicit masterwork',async()=>{
    const raw={class:'Barbarian',season:16,name:'Whirlwind',skillTree,
        gear:{Helm:"Juggernaut's Aspect"},newStats:{Helm:[null,'Strength','Maximum Life']},
        greaterAffixes:{Helm:[null,1,null]},masterworking:{Helm:[0,0,1]}};
    for(const [flags,expected] of [[[0,0,1],[0,1]],[[0,1,1],[undefined,undefined]],[[0,0,3],[0,undefined]]]){
        raw.masterworking.Helm=flags;
        const [v]=(await adapter({url,fetch:mock(raw),data})).variants;
        assert.deepEqual(v.gear[0].mods.map(m=>m.critLevel),expected);
        assert.equal(v.gear[0].mods[0].greater,true);
        assert.equal(v.gear[0].quality,undefined);
        assert.deepEqual(v.raw.masterworking.Helm,flags);
    }
});
