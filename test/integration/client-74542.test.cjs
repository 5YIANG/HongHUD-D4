const test=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync,readdirSync}=require('node:fs');
const {join}=require('node:path');
const {gunzipSync}=require('node:zlib');
const records=process.env.D4_CLIENT_74542;
const snapshots=process.env.D4_PLATFORM_REPLAY;
const catalog=JSON.parse(gunzipSync(readFileSync(join(__dirname,'../../data/import-catalog.json.gz'))));

test('3.3.1.74542 cross-group references preserve identity, including exceptions',()=>{
    assert.equal(catalog.build,74542);
    assert.equal(Object.keys(catalog.aspectAffixes).length,607);
    const targets=new Set(Object.values(catalog.aspectAffixes));
    for(const row of catalog.aspect){
        assert.ok(targets.has(row.id),row.key);
        assert.equal(catalog.group[row.id],104);
        assert.equal('Affix_'+catalog.sno[row.id],row.key);
    }
    assert.equal(catalog.aspectAffixes.Asp_Legendary_Druid_049,2542658);
    assert.equal(catalog.aspectAffixes.Asp_Legendary_Druid_114,2542976);
    assert.deepEqual(catalog.barbarianBodySlots[11],['Mace2H']);
    assert.deepEqual(catalog.barbarianBodySlots[12],['Axe2H','Polearm','Sword2H']);
    assert.equal(catalog.sno[2059813],'2HPolearm_Unique_Generic_001');
    assert.equal(catalog.itemTypes[catalog.sno[2059813]],'Polearm');
    assert.equal(catalog.sno[2646275],'S14_2HPolearm_Unique_Generic_001');
    assert.equal(catalog.fakeGems.SoJ_FakeGem_Skull,2684015);
    for(const row of catalog.gem)assert.equal('Item_'+catalog.sno[row.id],row.key);
});

function verifySnapshots(folder,verifySeasonal=false) {
    const toc=JSON.parse(readFileSync(join(records,'CoreTOC_flat.json')));
    function read(kind,key,ext,group){
        const prefix=kind==='StringList'?'enUS_Text':'base';
        const row=JSON.parse(readFileSync(join(records,'verify74542',prefix+'-meta-'+kind+'-'+key+'.'+ext+'.json')));
        assert.deepEqual(toc[row.__snoID__],[key,group]);
        return row;
    }
    const affix=key=>read('Affix',key,'aff',104);
    const counts={};
    for(const file of readdirSync(folder).filter(f=>/^(mo|ib|mr|db)_\w+\.json$/.test(f))){
        const b=JSON.parse(readFileSync(join(folder,file)));
        const totals=counts[b.source.platform]??={aspects:0,rolls:0,families:0,uniques:0};
        if(verifySeasonal){
            assert.equal(b.source.clientBuild,74542);
            assert.equal(b.source.season,16);
            function check(key,rows){
                assert.equal(rows.find(r=>r.key===key)?.id,affix(key).__snoID__,key);
            }
            for(const {source} of b.variants){
                for(const g of Object.values(source.gear)){
                    if(g.horadric?.key)check(g.horadric.key,catalog.talisman.horadric.affixes);
                }
                for(const [i,t] of (source.charms||[]).entries()){
                    for(const m of t?.mods||[])check(m.name,catalog.talisman.affixes[i?'charm':'seal']);
                    if(b.source.platform==='Mobalytics' && t?.mods?.length){
                        totals.talismanRolls=(totals.talismanRolls||0)+t.mods.length;
                        if(i && !t.key){
                            assert.equal(t.icon,undefined);
                            assert.deepEqual(t.mods.map(m=>m.name),['Talisman_Charm_Movement_Speed']);
                            assert.ok(b.charmCatalog.affixes.charm.some(a=>a.key===t.mods[0].name));
                            totals.ambiguousCharms=(totals.ambiguousCharms||0)+1;
                        }
                    }
                }
            }
        }
        for(const v of b.variants)for(const g of Object.values(v.source.gear)){
            for(const key of [g.key,g.transfiguredAspect].filter(k=>k?.startsWith('Affix_'))){
                const a=affix(key.slice(6));
                assert.equal(b.gearEffects.aspect[key].id,a.__snoID__);
                const name=read('StringList',key,'stl',42).arStrings.find(s=>s.szLabel==='Name').szText;
                assert.ok(catalog.en.aspects[key].toLowerCase().includes(name.toLowerCase().replace(/^of (the )?/,'')),key);
                totals.aspects++;
            }
            if(g.type==='uniqueItem'){
                const item=read('Item',g.key,'itm',73);
                assert.equal(b.gearEffects.uniqueItem[g.key].id,item.__snoID__);
                assert.equal(read('ItemType',g.itemType,'itt',98).__snoID__,item.snoItemType.__raw__);
                totals.uniques++;
            }
            for(const m of g.mods){
                if(!m.name){
                    assert.ok(m.candidates.length>1);
                    if(m.tempered){
                        const effect=catalog.temperEffects.find(e=>e.template===m.labelKey);
                        assert.ok(m.label && effect);
                        assert.deepEqual([...m.candidates].sort(),[...effect.candidates].sort());
                        for(const key of m.candidates)assert.equal(affix(key).bIsTemperedAffix,1);
                        totals.unranked=(totals.unranked||0)+1;
                        continue;
                    }
                    for(const key of m.candidates)assert.equal(affix(key).gbidAffixFamily.__raw__,m.family);
                    totals.families++;
                    continue;
                }
                const record=affix(m.name);
                assert.equal(b.gearMods[m.name].snoAffix,record.__snoID__);
                assert.equal(b.gearMods[m.name].tempered,!!record.bIsTemperedAffix);
                totals.rolls++;
            }
        }
    }
    return counts;
}

test('public builds vs 74542 raw Affix, Item, ItemType and English name records',{skip:!records||!snapshots},()=>{
    const counts=verifySnapshots(snapshots);
    assert.equal(Object.keys(counts).length,4);
    assert.deepEqual(counts.Mobalytics,{aspects:36,rolls:239,families:1,uniques:16});
    console.log(counts);
});

const articles=process.env.D4_S16_ARTICLE_REPLAY;
test('S16 25 article builds retain 74542 affix IDs, weapon types and tempered flags',
    {skip:!records||!articles},()=>{
    assert.deepEqual(verifySnapshots(articles,true),{
        Mobalytics:{aspects:362,rolls:2098,families:5,unranked:3,uniques:101,talismanRolls:269,ambiguousCharms:4},
        InfinityBuilds:{aspects:290,rolls:2178,families:0,uniques:152}
    });
});
