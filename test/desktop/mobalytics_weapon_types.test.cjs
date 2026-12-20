const test=require("node:test");
const assert=require("node:assert/strict");
const {readFileSync,readdirSync}=require("node:fs");
const {join}=require("node:path");

const folder=process.env.D4_S16_ARTICLE_REPLAY;

test("S16 74542 Mobalytics leaves all 38 untyped weapon aspects unbound", {skip:!folder},()=>{
    const implicit={},byClass={};
    for(const file of readdirSync(folder).filter(f=>/^mo_\w+\.json$/.test(f))){
        const build=JSON.parse(readFileSync(join(folder,file),"utf8"));
        assert.equal(build.source.clientBuild,74542);
        assert.ok(!build.source.issues.some(s=>/武器类型|武器子类型/.test(s)));
        const slots={
            5:build.class==="Rogue"?"ranged-weapon":"weapon",
            6:"dual-wield-weapon-1",12:build.class==="Barbarian"?"slashing-weapon":"offhand",
            13:"dual-wield-weapon-2"
        };
        for(const {source} of build.variants){
            const raw=source.raw;
            for(const [id,item] of Object.entries(source.gear)){
                if(item.itemType)continue;
                assert.equal(item.itemType,null);
                const slot=slots[id];
                const entity=raw.genericBuilder.slots.find(s=>s.gameSlotSlug===slot).gameEntity;
                assert.equal(entity.entity.__typename,"D4Aspect");
                const priority=raw.equipmentPriorityList.filter(p=>p.type===slot&&p.slug===entity.slug);
                assert.equal(priority.length,1);
                const ids=entity.modifiers.implicitStats.filter(Boolean).map(x=>x.id);
                assert.deepEqual(priority[0].modifiers.filter(m=>m.type==="implicit").map(m=>m.slug),ids);
                const key=ids.join(",")||"empty";
                implicit[key]=(implicit[key]||0)+1;
                byClass[build.class]=(byClass[build.class]||0)+1;
            }
        }
    }
    assert.deepEqual(implicit,{empty:29,"block-chance":3,"critical-strike-damage":3,
        "vulnerable-damage":1,"damage-over-time":2});
    assert.deepEqual(byClass,{Barbarian:10,Spiritborn:6,Warlock:5,Rogue:6,Paladin:2,Sorcerer:8,Necromancer:1});
});
