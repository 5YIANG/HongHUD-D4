// Offline inputs: documented D4 planner directories and CoreTOC for the installed build.
import {readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';

const root=process.argv[2];
if(!root || root.startsWith('--')) throw Error('Specify the input directory (see docs/import-platforms.md)');
const read=file=>JSON.parse(readFileSync(join(root,file),'utf8'));
const en=key=>read('en-'+key+'.json');
const data={};
for(const [name,rows] of Object.entries(read('dirs.json'))){
    const key=name.startsWith('zhCN_')?name.slice(5):name.includes('/paragon_zhCN.json')?'paragon':'';
    if(['paragon','warplan','skills','skilltree','affix','aspect','uniqueItem','gem','rune','mercenary','talisman','expertise','horadricPower'].includes(key))data[key]=rows;
}
if(!Array.isArray(data.affix))data.affix=data.affix.affix;
const items=JSON.parse(readFileSync(new URL('../../data/game-items.json',import.meta.url)));
if(items.build!==74542)throw Error('Recheck group IDs before changing client version');
data.build=items.build;
data.sno={}; data.group={};
const toc=read('CoreTOC_flat.json');
for(const [id,[name,group]] of Object.entries(toc)){
    if([29,73,104,111,128,141].includes(group)){data.sno[id]=name;data.group[id]=group}
}
// Rebuilt 3.3.1.74542, DiabloTools/d4data 889e094f956f30355951c9250c7e079a336f62f2.
const verify=(ok,label)=>{if(!ok)throw Error('74542 reference mismatch: '+label)};
function client(file,group,key){
    const row=read('verify74542/'+file+'.json');
    const [name,g]=toc[row.__snoID__]||[];
    verify(name===key&&g===group,file);
    return row;
}
const def=(type,name,ext,group)=>client('base-meta-'+type+'-'+name+'.'+ext,group,name);
const strings=name=>Object.fromEntries(client('enUS_Text-meta-StringList-'+name+'.stl',42,name).arStrings.map(s=>[s.szLabel,s.szText]));
const item=name=>def('Item',name,'itm',73);
const affix=name=>def('Affix',name,'aff',104);
// These recipes identify the effect but do not supply a shared gbidAffixFamily.
data.temperEffects=[];
for(const [manual,effect,attribute,param] of [
    ['Generic_Weapon_FlatDamageNight','Generic_LuckyHit_FlatDamage_ElementalSurge_Poison',-2147483355,4],
    ['Paladin_Utility_Aura','Duration_Paladin_Arbiter',995,2360526]
]){
    const candidates=[1,2,3].map(tier=>{
        const recipe=def('Recipe','Tempering_'+manual+'_Tier'+tier,'rcp',49);
        const key='Tempered_'+effect+'_Tier'+tier,row=affix(key);
        const attr=row.ptItemAffixAttributes[0].tAttribute;
        verify(row.bIsTemperedAffix===1 && attr.eAttribute===attribute && attr.nParam===param &&
            recipe.temperingData.arTemperedAffixes.some(a=>a.snoAffix.__raw__===row.__snoID__),key);
        return key;
    });
    const template=data.affix.find(a=>candidates.includes(a.key)&&a.descTpl);
    verify(template&&template.id===affix(template.key).__snoID__,effect);
    data.temperEffects.push({candidates,template:template.key});
}
const whirlwind=def('Power','Barbarian_Whirlwind','pow',29);
const arsenal=def('ItemRequirement','AnyBarbArsenal','irq',116);
verify(whirlwind.snoSkillRequirement.__raw__===arsenal.__snoID__&&arsenal.bAnyWeapon===1&&
    data.skills.find(s=>s.id===whirlwind.__snoID__)?.arsenalOptions.includes('blunt'),'Whirlwind arsenal');
const diamond=item('Talisman_Seal_MythicUnique_03');
const discount=affix('Talisman_SealAffix_Ancestral_03');
verify(diamond.__snoID__===2622269&&diamond.arForcedAffixes.some(a=>a.__raw__===discount.__snoID__)&&
    discount.ptItemAffixAttributes.some(a=>a.tAttribute.__eAttribute_name__==='Set_Item_Discount'&&a.tAttribute.szAttributeFormula.value==='1'),
    'Seal of the Diamond Mind');
data.aspectAffixes={};
for(const [name,group] of Object.values(toc)){
    if(group!==128||name==='Axe Bad Data')continue;
    const a=def('Aspect',name,'asp',128).snoAffix;
    verify(a.__group__===104&&data.group[a.__raw__]===104&&data.sno[a.__raw__]===a.name,name);
    data.aspectAffixes[name]=a.__raw__;
}
const referenced=new Set(Object.values(data.aspectAffixes));
for(const a of data.aspect)verify(referenced.has(a.id)&&a.key==='Affix_'+data.sno[a.id],a.key);
data.fakeGems={};
for(const [name,group] of Object.values(toc)){
    if(group!==73||!name.startsWith('SoJ_FakeGem_'))continue;
    const record=item(name);
    verify(record.snoItemType.name==='SoJFakeGem'&&record.snoPowerUpPower.name==='SoJ_UseOnPickup_Power',name);
    data.fakeGems[name]=record.__snoID__;
}
const general=read('verify74542/base-meta-Reputation-Warplans_General.rep.json');
const points=general.arReputationLevelList.flatMap(x=>x.arRewards)
    .filter(x=>x.eRewardType===5&&x.snoGenericSkillTree?.__raw__===2664507&&x.snoGenericSkillTree?.name==='Warplans_General')
    .reduce((n,x)=>n+x.dwAmount,0);
verify(points===12,'Warplans_General');
data.warplan.find(b=>b.key==='Warplans_General').maxPoints=points;
for(const type of ['Axe','Mace','Sword','Flail','Dagger']){
    const k='X2_'+(['Flail','Dagger'].includes(type)?'VeryFast':'Fast')+'_Weapon_Damage_1H'+type,a=affix(k);
    verify(data.affix.some(r=>r.key===k&&r.id===a.__snoID__&&r.family===a.gbidAffixFamily.__raw__),k);
}
const barbMask=affix('S04_SkillRankBonus_Barb_Core_Whirlwind').fAllowedForPlayerClass;
verify(barbMask.filter(Boolean).length===1,'Barbarian class index');
const weaponSlots={11:[],12:[],14:[],15:[]};
for(const [name,group] of Object.values(toc)){
    if(group!==98||name==='Axe Bad Data')continue;
    const t=def('ItemType',name,'itt',98);
    if(!t.fUsableByClass[barbMask.indexOf(1)])continue;
    for(const slot of t.arBodySlots)weaponSlots[slot]?.push(name);
}
for(const names of Object.values(weaponSlots))names.sort();
data.barbarianBodySlots=weaponSlots;
for(const g of data.gem)verify(data.group[g.id]===73&&'Item_'+data.sno[g.id]===g.key,g.key);
const types=Object.fromEntries(Object.entries(items.ItemType).map(([k,t])=>[t.sno,k]));
data.itemTypes=Object.fromEntries(Object.entries(items.Item).map(([k,i])=>[k,types[i.snoItemType]]));
// S16 planner bases that have no corresponding game-items.json entry.
for(const key of [
    '1HMace_Legendary_Generic_001','2HCrossbow_Legendary_Generic_001','1HDagger_Legendary_Generic_005',
    '1HAxe_Legendary_Generic_001','1HFocus_Legendary_Generic_005','2HBow_Legendary_Generic_001',
    '2HSword_Legendary_Generic_001',
    '1HWand_Legendary_Generic_001',
    '1HShield_Legendary_Generic_002',
    '2HBow_Legendary_Generic_003',
    'X1_2HScythe_Legendary_Necro_12',
    'Merc_Bartering_1HSword_Legendary',
    'X2_1HDagger_Legendary_Generic_base10',
    'X2_1HFocus_Legendary_Generic_base11',
    '2HMace_Magic_Generic_001',
    'X1_2HPolearm_Legendary_Spiritborn_07',
    '1HSword_Any_Generic_001_Gambling',
    '1HMace_Magic_Generic_001',
    '2HMace_Rare_Barb_Crafted_15',
    'X1_2HPolearm_Legendary_Spiritborn_09',
    '1HMace_Rare_Barb_Crafted_21',
    'X1_2HPolearm_Legendary_Spiritborn_05',
    'X1_2HQuarterstaff_Legendary_Spiritborn_03',
    'X2_1HFocus_Legendary_Generic_uniq20'
]){
    const ref=item(key).snoItemType;
    verify(toc[ref.__raw__]?.[0]===ref.name&&toc[ref.__raw__]?.[1]===98,key);
    data.itemTypes[key]=ref.name;
}
// Keep the exact client type in both the item and its effect definition.
// The display directory groups book focuses and totems under broader labels.
for(const key of ['1HFocus_Unique_Sorc_100','1HTotem_Unique_Druid_01_x2']){
    const base=item(key),row=data.uniqueItem.find(u=>u.key===key);
    const type=def('ItemType',base.snoItemType.name,'itt',98);
    verify(row.id===base.__snoID__ && base.snoItemType.__raw__===type.__snoID__ &&
        data.itemTypes[key]===base.snoItemType.name,key);
    row.equipType=base.snoItemType.name;
}
// Further Item → snoItemType references from build 74542, outside game-items.json.
Object.assign(data.itemTypes,{
    X1_QST_Sword_Legendary_Generic_Akarats_Sword:'Sword',
    X2_2HSword_Legendary_Generic_uniq21:'Sword2H','2HSword_Unique_Generic_001':'Sword2H',
    '2HStaff_Legendary_Sorcerer_006':'Staff','1HSword_Legendary_Generic_001':'Sword',
    X2_1HFlail_Legendary_Generic_uniq07:'Flail',X2_1HMace_Legendary_Generic_base11:'Mace',
    '2HMace_Legendary_Generic_006':'Mace2H',X2_2HPolearm_Legendary_Generic_base11:'Polearm'
});
const labels=rows=>Object.fromEntries(rows.map(r=>[r.key,r.name]));
const enAffix=en('affix'), enBoards=en('paragon'), enSkills=en('skills');
const affixes=enAffix.affix||enAffix;
data.en={items:labels(en('uniqueItem')),aspects:labels(en('aspect')),boards:{},glyphs:{},mercenary:en('mercenary'),
    temperGroups:Object.fromEntries(affixes.filter(r=>r.tempered && r.groupName).map(r=>[r.key,r.groupName])),
    affixes:Object.fromEntries(affixes.map(r=>[r.key,(r.descTpl||'').replace(/\{\/?(?:c(?:_\w+)?|u|b|i)\}/g,'').replace(/\[[^\]\n]*\{VALUE\d*\}[^\]\n]*\]|\{VALUE\d*\}/gi,'').replace(/^[ +%x×\t-]+|[ +%x×\t-]+$/g,'')]))};
data.en.glyphsByClass={};
for (const [char,cls] of Object.entries(enBoards)){
    for(const [k,b] of Object.entries(cls.board||{}))data.en.boards[k]=b.name;
    if(!cls.glyph)continue;
    const labels=data.en.glyphsByClass[char]={};
    for(const [k,g] of Object.entries(cls.glyph)){
        if(!data.paragon[char]?.glyph?.[k]||!g.name)continue;
        labels[k]=g.name;
        // Shared glyph keys can have distinct class-localized names.
        const common=data.en.glyphs;
        common[k]=Object.hasOwn(common,k)&&common[k]!==g.name?null:g.name;
    }
}
data.warNames={};
for(const branch of en('warplan')){
    const names={};
    for(const n of branch.nodes)if(n.name?.trim())names[n.name.trim()]=n.id;
    data.warNames[branch.key]=names;
}
// Match translations only by the same source identifier in both locales.
const locale={};
for(const key of ['skills','aspect','uniqueItem','affix','gem','rune','expertise']){
    const rows=key==='skills'?enSkills:key==='affix'?affixes:en(key);
    const zh=new Map(data[key].map(x=>[x.key,x]));
    locale[key]={};
    for(const r of rows){
        const src=zh.get(r.key);
        if(!src||src.id!==r.id)continue;
        const extra=['armor','damage','damageDetails','implict','equipTypeName'].filter(k=>typeof r[k]==='string');
        locale[key][r.key]=Object.fromEntries(['name','descTpl','desc','affixesDesc','flavor','mods',...extra].filter(k=>r[k]!=null)
            .map(k=>[k,k==='mods'?r[k].map(({id,name,desc,rankedDesc})=>({id,name,desc,rankedDesc})):r[k]]));
    }
}
locale.boards=data.en.boards;
// Share only the localized attribute text, never another roll's ranges, recipe or eligibility.
const descriptions=strings('AttributeDescriptions');
for(const [key,other] of [['CritChance','S04_CritChance'],
    ['S04_Resource_Cost_Reduction_AllClasses','S04_Resource_Cost_Reduction_AllClasses_Lesser'],
    ['Tempered_Damage_Generic_Type_Physical_Tier2','Tempered_Damage_Generic_Type_Physical_Tier3']]){
    const record=affix(key),reference=affix(other);
    const spec=record.ptItemAffixAttributes[0].tAttribute,ref=reference.ptItemAffixAttributes[0].tAttribute;
    const zh=data.affix.find(r=>r.key===other);
    verify(spec.eAttribute===ref.eAttribute&&spec.nParam===ref.nParam&&zh.attributes[0].id===spec.eAttribute&&
        descriptions[spec.__eAttribute_name__].includes('*100')&&zh.descTpl.includes('*100'),key);
    data.affix.push({key,id:record.__snoID__,tempered:!!record.bIsTemperedAffix,descTpl:zh.descTpl});
    locale.affix[key]={descTpl:locale.affix[other].descTpl};
}
// A legacy Grandfather shares the fixed power's text and value, not S14's item ID or implicit rolls.
const old='2HSword_Unique_Generic_001',modern='S14_'+old;
const current=data.uniqueItem.find(r=>r.key===modern);
for(const key of [old,modern]){
    const effect=affix(key),attribute=effect.ptItemAffixAttributes[0].tAttribute;
    verify(item(key).arForcedAffixes.some(a=>a.__raw__===effect.__snoID__)&&
        item(key).snoItemType.__raw__===446799&&attribute.__eAttribute_name__==='Affix_Value_1'&&
        attribute.szAttributeFormula.value==='120'&&strings('Affix_'+key).Desc.includes('[Affix_Value_1|%x|]'),key);
}
verify(current.oldKey===old&&strings('Item_'+old).Name===locale.uniqueItem[modern].name,old);
const legacyText=row=>({name:row.name,affixesDesc:row.affixesDesc.filter(x=>x.startsWith('{c_mythic}')&&x.includes('120%'))});
data.legacyUnique={key:old,id:item(old).__snoID__,isMythic:true,equipType:current.equipType,...legacyText(current)};
locale.uniqueItem[old]=legacyText(locale.uniqueItem[modern]);
verify(data.legacyUnique.affixesDesc.length===1&&locale.uniqueItem[old].affixesDesc.length===1,old);
// The two Crowns have distinct Item and Affix IDs. Share only verified text.
const crown='OWCSMP_Crown',crownPower='X2_Helm_Unique_Generic_100';
const crownText=prefix=>{
    const base=item(prefix+crown),power=affix(prefix+crownPower);
    verify(base.snoItemType.name==='Helm' && base.arForcedAffixes.length===1 &&
        base.arForcedAffixes[0].__raw__===power.__snoID__&&!power.ptItemAffixAttributes.length,prefix+crown);
    return strings('Affix_'+prefix+crownPower).Desc.replace(/\{[^}]+\}/g,'');
};
verify(crownText('')===crownText('S14_') && strings('Item_'+crown).Name===locale.uniqueItem['S14_'+crown].name,crown);
const crownRow=data.uniqueItem.find(row=>row.key==='S14_'+crown);
data.uniqueItem.push({key:crown,id:item(crown).__snoID__,equipType:'Helm',name:crownRow.name,affixesDesc:crownRow.affixesDesc});
locale.uniqueItem[crown]={name:locale.uniqueItem['S14_'+crown].name,affixesDesc:locale.uniqueItem['S14_'+crown].affixesDesc};
locale.glyphs=data.en.glyphs;
locale.glyphsByClass=data.en.glyphsByClass;
locale.skillIds=Object.fromEntries(enSkills.map(s=>[s.id,s.key]));
locale.glyphKeys={};
for(const [cls,p] of Object.entries(data.paragon)){
    const glyphs=locale.glyphKeys[cls]={};
    for(const [key,g] of Object.entries(p.glyph||{})){
        if(g.name)glyphs[g.name]=Object.hasOwn(glyphs,g.name)?null:key;
    }
}
locale.branches=Object.fromEntries(en('warplan').map(b=>[b.key,b.name]));
const tal=en('talisman'),merc=data.en.mercenary;
locale.talisman=Object.fromEntries([...tal.seal,...tal.charm].map(({key,name,affixesDesc})=>[key,{name,affixesDesc}]));
locale.talismanAffix=Object.fromEntries([...tal.affixes.charm,...tal.affixes.seal,...tal.horadric.affixes].map(({key,desc,descTpl})=>[key,{desc,descTpl}]));
// Hellfire Torch is a Charm even when its forced affix also occurs on seals.
const torch='S15_Charm_Unique_HellfireTorch',forced=item(torch).arForcedAffixes.map(ref=>ref.__raw__);
function torchClasses(record,key){
    const classes=data.talisman.charm.find(c=>c.key===torch).char.filter(c=>c!=='Generic');
    const mask=record.fAllowedForPlayerClass;
    verify(mask.length===classes.length,torch);
    if(mask.every(v=>v===1))return classes;
    const ref=affix(key+'_IQM');
    verify(JSON.stringify(ref.fAllowedForPlayerClass)===JSON.stringify(mask),torch);
    return data.talisman.horadric.affixes.find(a=>a.id===ref.__snoID__).classes;
}
const stats=data.talisman.affixes.seal.find(a=>a.key==='HellfireTorch_All_Stats_20pct');
verify(forced.includes(stats.id)&&stats.id===affix(stats.key).__snoID__,stats.key);
data.talisman.affixes.charm.push({...stats,itemType:['Charm'],charType:torchClasses(affix(stats.key),stats.key)});
const torchText=(t,index)=>t.charm.find(c=>c.key===torch).affixesDesc[index];
for(const [key,expected] of [
    ['HellfireTorch_All_Skills_4',[[1160,-1,'FloatRandomRangeWithInterval(3,1,4)']]],
    ['HellfireTorch_ExtraUnique',[[833,-1,'1']]],
    ['HellfireTorch_Sorc_04',[[829,2248932,'1'],[833,-1,'1']]],
    ['HellfireTorch_Rogue_03',[[829,2296520,'1'],[833,-1,'1']]],
    ['HellfireTorch_Rogue_05',[[829,2296524,'1'],[833,-1,'1']]]
]){
    const record=affix(key),attrs=record.ptItemAffixAttributes.map(a=>a.tAttribute);
    verify(JSON.stringify(attrs.map(a=>[a.eAttribute,a.nParam,a.szAttributeFormula.value]))===JSON.stringify(expected),key);
    const skill=attrs[0].eAttribute===1160;
    if(skill)verify(forced.includes(record.__snoID__),key);
    const text=t=>{
        const desc=torchText(t,skill?2:3);
        if(attrs.length===1)return desc;
        const bonus=t.horadric.affixes.find(a=>a.key===key+'_IQM');
        verify(bonus.attributes[0].param===attrs[0].nParam&&bonus.attributes[0].value===1&&
            bonus.attributes[0].id===829&&toc[attrs[0].nParam][0]===bonus.setKey,key);
        return bonus.descTpl+' '+desc;
    };
    const tpl=desc=>skill?desc.replace('[1 - 4]','{VALUE}'):desc;
    data.talisman.affixes.charm.push({key,id:record.__snoID__,itemType:['Charm'],charType:torchClasses(record,key),desc:text(data.talisman),
        descTpl:tpl(text(data.talisman)),attributes:attrs.map(a=>({id:a.eAttribute,param:a.nParam,value:a.szAttributeFormula.value}))});
    locale.talismanAffix[key]={desc:text(tal),descTpl:tpl(text(tal))};
}
locale.mercenary=Object.fromEntries([...merc.mecenaries,...merc.skills,...merc.opportunity].map(({key,name,desc})=>[key,{name,desc}]));
for(const skill of enSkills)if(skill.active&&data.group[skill.id]===29&&locale.skills[skill.key])
    locale.mercenary[data.sno[skill.id]]={desc:skill.name};
locale.war=Object.fromEntries(en('warplan').flatMap(b=>b.nodes.filter(n=>n.name).map(n=>[b.key+'/'+n.id,{name:n.name,desc:n.desc}])));
for(const [name,obj] of [['import-catalog',data],['import-enUS',locale]]){
    const bytes=gzipSync(JSON.stringify(obj),{level:9});
    console.log(name,bytes.length,createHash('sha256').update(bytes).digest('hex'));
    if(process.argv.includes('--write'))writeFileSync(new URL('../../data/'+name+'.json.gz',import.meta.url),bytes);
}
