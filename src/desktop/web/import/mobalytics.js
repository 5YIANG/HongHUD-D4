(async function mobalytics({doc,catalog}) {
    const {data,wait,list,text,raw,issues,warn,norm,unique,classOf,forClass,equipment,socket,charm,mercenary}=catalog;
    function extract() {
        for(const script of doc.querySelectorAll("script")) {
            const m=/^\s*window\.__PRELOADED_STATE__\s*=\s*(\{[\s\S]*\})\s*;?\s*$/.exec(script.textContent);
            if(!m) continue;
            let state;
            try { state=JSON.parse(m[1]); } catch {continue;}
            // Query positions vary. Do not collect documents in recommendations or comments.
            const pending=[state],titles=new Map(),docs=[];
            while(pending.length) {
                const x=pending.pop(),d=x.userGeneratedDocumentBySlug?.data;
                if(list(d?.data?.buildVariants?.values).length) docs.push(d);
                for(const child of list(x.childrenVariants)) if(child?.id!=null&&text(child.title)) titles.set(String(child.id),child.title);
                for(const [key,v] of Object.entries(x)) {
                    if(v&&typeof v==="object"&&!/^(?:accountStore|comments|recommendations|featuredBuilds|buildVariants)$/.test(key)) pending.push(v);
                }
            }
            if(docs.length>1) throw Error("发现多个主构筑，请使用独立构筑链接");
            if(docs.length) return {document:docs[0],titles};
        }
    }
    const {document,titles}=await wait(extract);
    const build=document.data,tags=list(document.tags?.data),variants=build.buildVariants.values;
    const classTag=tags.find(t=>t?.groupSlug==="class");
    const char=classOf(classTag?.slug)||classOf(classTag?.name);
    if(!char) throw Error("Mobalytics 职业未识别");
    const season=tags.map(t=>text(t?.name).match(/^Season\s+(\d+)$/i)).find(Boolean);
    const c=forClass(char);
    const fields=["id","name","genericBuilder","customTrees","customBuilders","skillTree","assignedSkills","paragon","mercenary","warPlan","equipmentPriorityList","talismansPriorityList"];
    const slots=new Map(Object.entries({helm:0,"chest-armor":1,gloves:2,pants:3,boots:4,amulet:8,"ring-1":9,"ring-2":10,
        ...(char==="Barbarian"?{"bludgeoning-weapon":5,"dual-wield-weapon-1":6,"dual-wield-weapon-2":13,"slashing-weapon":12}:
            char==="Rogue"?{"ranged-weapon":5,"dual-wield-weapon-1":12,"dual-wield-weapon-2":13}:{weapon:5,"main-hand":5,offhand:12,"off-hand":12})}));
    const affixes=new Map();
    for(const row of list(data.affix)) {
        const label=data.en?.affixes?.[row.key];
        if(!label||list(row.charType).length&&!row.charType.includes(char)&&!row.charType.includes("Generic")) continue;
        const group=data.en?.temperGroups?.[row.key];
        for(const name of group?[label,group+"-"+label]:[label]) {
            const id=norm(name);
            if(!affixes.has(id)) affixes.set(id,[]);
            const rows=affixes.get(id);
            if(!rows.some(r=>r.id===row.id && r.key===row.key)) rows.push(row);
        }
    }
    const setEffects=new Map([
        // 74542 uses MaximimLife and DamageFromBehind internally, but the
        // respective set descriptions grant maximum life and close damage.
        ["legacy-of-the-sightless-maximum-life","Talisman_SealAffix_Set_Rogue_05_MaximimLife"],
        ["way-of-the-blurring-blade-damage-to-close-enemies","Talisman_SealAffix_Set_Rogue_02_DamageFromBehind"],
        ["spellbound-steel-shadow-damage","Talisman_SealAffix_Set_Rogue_04_ShadowDamage"],
        ["applied-alchemy-trap-skills","Talisman_SealAffix_Set_Rogue_03_TrapSkillRanks"],
        ["kwatlis-grace-vulnerable-damage","Talisman_SealAffix_Set_Spiritborn_04_VulnerableDamage"],
        ["rezokas-rage-maximum-ferocity","Talisman_SealAffix_Set_Spiritborn_03_MaxFerocity"],
        ["shadow-of-harash-cooldown-reduction-to-abyss-skills","Talisman_SealAffix_Set_Warlock_03_AbyssCDR"],
        ["shadow-of-harash-abyss-skill-damage","Talisman_SealAffix_Set_Warlock_03_AbyssDamage"],
        ["shadow-of-harash-shadow-damage","Talisman_SealAffix_Set_Warlock_03_ShadowDamage"],
        ["tal-rashas-threefold-way-mana-when-a-mastery-skill-is-triggered","Talisman_SealAffix_Set_Sorcerer_04_PlusManaWhenCastingMasterySkill"],
        ["tal-rashas-threefold-way-damage","Talisman_SealAffix_Set_Sorcerer_04_AllDamage"],
        ["cains-wild-lightning-shock-skill-damage","Talisman_SealAffix_Set_Sorcerer_03_ShockSkillDamage"],
        ["habacalvas-cauldron-life-on-hit","Talisman_SealAffix_Set_Sorcerer_01_LifeOnHit"],
        ["habacalvas-cauldron-pyromancy-cooldown-reduction","Talisman_SealAffix_Set_Sorcerer_01_PyromancyCDR"],
        ["habacalvas-cauldron-fire-damage","Talisman_SealAffix_Set_Sorcerer_01_FireDamage"],
        ["habacalvas-cauldron-pyromancy-skill-damage","Talisman_SealAffix_Set_Sorcerer_01_PyromancyDamage"],
        ["berserkers-crucible-damage-reduction-while-berserking","Talisman_SealAffix_Set_Barbarian_02_DamageReduction_WhileBerserking"],
        ["berserkers-crucible-elite-damage","Talisman_SealAffix_Set_Barbarian_02_BerserkDamage"],
        ["sescherons-fury-damage-reduction","Talisman_SealAffix_Set_Barbarian_01_DamageReduction"],
        ["sescherons-fury-damage","Talisman_SealAffix_Set_Barbarian_01_AllDamage"]
    ]);
    function horadric(slug) {
        const count=text(slug).match(/^1-set-count-to-(.+)$/);
        const row=unique(list(data.talisman?.horadric?.affixes).filter(x=>count?
            x.kind==="setCount"&&norm(data.talisman.itemSets?.[x.setKey]?.engName)===norm(count[1]):
            x.key===setEffects.get(slug)));
        if(row) return {key:row.key};
    }
    // Client enUS labels. The internal DualWield affix is displayed as Martial Skills.
    const charmStats=new Map([
        ["all-stats","Talisman_Charm_CoreStats_All"],
        ["movement-speed","Talisman_Charm_Movement_Speed"],
        ["resistance-to-all-elements","Talisman_Charm_Resistance_All_Percent"],
        ["cold-resistance","Talisman_Charm_Resistance_Single_Cold"],
        ["fire-resistance","Talisman_Charm_Resistance_Single_Fire"],
        ["lightning-resistance","Talisman_Charm_Resistance_Single_Lightning"],
        ["poison-resistance","Talisman_Charm_Resistance_Single_Poison"],
        ["shadow-resistance","Talisman_Charm_Resistance_Single_Shadow"],
        ["ranks-to-core-skills","Talisman_Charm_Affix_SkillRankBonus_Generic_Category_Core"],
        ["ranks-to-imbuements-skills","Talisman_Charm_SkillRankBonus_Rogue_Category_Imbuements"],
        ["ranks-to-grenade-skills","Talisman_Charm_SkillRankBonus_Rogue_Category_Grenade"],
        ["ranks-to-trap-skills","Talisman_Charm_SkillRankBonus_Rogue_Category_Trap"],
        ["ranks-to-disciple-skills","Talisman_Charm_SkillRankBonus_Paladin_Category_Disciple"],
        // Skill_Lightning / Skill_Fire are the 74542 skill tag identifiers;
        // the localized display names are Shock and Pyromancy.
        ["ranks-to-lightning-skills","Talisman_Charm_SkillRankBonus_Sorc_Category_Shock"],
        ["ranks-to-fire-skills","Talisman_Charm_SkillRankBonus_Sorc_Category_Pyromancy"],
        ["maximum-resource","Talisman_Charm_MaxResource_Percent"],
        ["physical-resistance","Talisman_Charm_Resistance_Single_Physical"],
        ["ranks-to-martial-skills","Talisman_Charm_SkillRankBonus_Barb_Category_DualWield"]
    ]);
    const sealStats=new Map([
        ["critical-strike-damage","Talisman_SealAffix_Normal_CritDamage"],
        ["resource-cost-reduction","Talisman_SealAffix_Normal_Resource_Cost_Reduction_AllClasses"],
        ["damage-percent-all-from-skills","Talisman_SealAffix_Normal_Damage_All"],
        ["talisman-charm-slot-count","Talisman_SealAffix_AdditionalCharmSlot"],
        ["1-charm-slot","Talisman_SealAffix_AdditionalCharmSlot"],
        ["ranks-to-imbuements-skills","Talisman_SealAffix_Set_Rogue_04_ImbuementSkillRanks"],
        ["poison-damage-multiplier-talisman-sealaffix-set-rogue-04-poisondamage","Talisman_SealAffix_Set_Rogue_04_PoisonDamage"],
        ["vulnerable-damage-multiplier-sealaffix-set-rogue-03-vulnerabledamage","Talisman_SealAffix_Set_Rogue_03_VulnerableDamage"],
        ["ultimate-cooldown-reduction-sealaffix-set-rogue-05-ultimateskillcdr","Talisman_SealAffix_Set_Rogue_05_UltimateSkillCDR"],
        ["ranks-to-ultimate-skills","Talisman_SealAffix_Set_Rogue_05_UltimateSkillRanks"],
        ["lightning-damage-multiplier-talisman-sealaffix-set-druid-03-damage","Talisman_SealAffix_Set_Druid_03_Damage_Lightning"],
        ["eagle-damage","Talisman_SealAffix_Set_Spiritborn_04_EagleDamage"],
        ["maximum-ferocity-stacks","Talisman_SealAffix_Set_Spiritborn_03_MaxFerocity"],
        ["shock-skill-damage","Talisman_SealAffix_Set_Sorcerer_03_ShockSkillDamage"],
        ["mana-when-a-mastery-skill-is-triggered","Talisman_SealAffix_Set_Sorcerer_04_PlusManaWhenCastingMasterySkill"]
    ]);
    function talisman(title,seal,m,generic) {
        let item=generic?{type:"HoradricSeal",itemQuality:generic,mods:[]}:charm(title,seal);
        // Two 74542 set items can share the full English name. Preserve
        // their common modifier without inventing a base item, icon or set.
        if(!item&&!seal&&text(title)) {
            const matches=list(data.talisman?.charm).filter(c=>norm(c.engName)===norm(title));
            if(matches.length>1&&matches.every(c=>c.type==="Charm"&&c.quality==="Set"&&list(c.char).includes(char)))
                item={type:"Charm",name:title,itemQuality:"Set",mods:[]};
        }
        if(!item) return null;
        const kind=seal?"seal":"charm";
        if(item.key)item.itemQuality=list(data.talisman?.[kind]).find(x=>x.key===item.key)?.quality;
        for(const a of list(seal?m.sealStats:m.charmStats).filter(Boolean)) {
            const eligible=x=>!list(x.charType).length||x.charType.includes(char)||x.charType.includes("Generic");
            let key=(seal?sealStats:charmStats).get(a.id);
            // 253 can also be a set-specific roll for Barbarian and Sorcerer.
            if(seal&&a.id==="damage") key=unique(list(data.talisman.affixes.seal)
                .filter(x=>eligible(x)&&list(x.attributes).some(attr=>attr.id===253)))?.key;
            if(item.key==="S15_Charm_Unique_HellfireTorch") {
                // A set-count target is not the separate IQM affix on equipment.
                const bonus=horadric(a.id);
                key=bonus?.key.startsWith("HellfireTorch_")?bonus.key.replace(/_IQM$/,""):undefined;
            }
            if(key&&!seal&&item.itemQuality==="Magic") key+="_MagicOnly";
            const row=key&&unique(list(data.talisman.affixes?.[kind]).filter(x=>x.key===key&&eligible(x)&&list(x.itemType).includes(item.type)));
            if(row) item.mods.push({name:row.key});
            else warn("护身符词缀仅保留原始标识");
        }
        return !item.key&&!seal&&!item.mods.length?null:item;
    }
    const bodies=data.barbarianBodySlots;
    const weaponTypes=char==="Barbarian"?{5:bodies[11],6:bodies[14],13:bodies[15],12:bodies[12]}:
        char==="Rogue"?{5:["Bow","Crossbow2H"],12:["Dagger","Sword"],13:["Dagger","Sword"]}:{};
    // Explicit weapon names in S16 implicitStats. The number/stat alone is
    // not an identifier. Check class/slot and the 74542 Item type reference.
    const implicitWeapons=new Map([
        ["bow-100-critical-strike-damage",["Rogue",[5],"2HBow","Bow"]],
        ["crossbow-100-vulnerable-damage",["Rogue",[5],"2HCrossbow","Crossbow2H"]],
        ["1h-sword-50-critical-strike-damage",["Rogue",[12,13],"1HSword","Sword"]],
        ["dagger-50-damage-to-close-enemies",["Rogue",[12,13],"1HDagger","Dagger"]],
        ["2h-mace-130-overpower-damage",["Warlock",[5],"2HMace","Mace2H"]],
        ["polearm-100-vulnerable-damage",["Spiritborn",[5],"2HPolearm","Polearm"]],
        ["2h-axe-100-damage-over-time",["Druid",[5],"2HAxe","Axe2H"]],
        ["staff-100-damage-over-time",["Sorcerer",[5],"2HStaff","Staff"]],
        ["wand-50-vulnerable-damage",["Sorcerer",[5],"1HWand","Wand"]]
    ]);
    function implicitWeapon(slot,m) {
        const implicit=unique(list(m.implicitStats).filter(Boolean));
        const match=implicitWeapons.get(implicit?.id);
        if(!match) return;
        const [owner,slots,prefix,type]=match;
        if(owner===char&&slots.includes(slot)&&Object.entries(data.itemTypes).some(([key,t])=>
            key.startsWith(prefix+"_")&&t===type)) return type;
    }
    // When the weapon is unspecified, exclude armor-only rolls without
    // selecting a subtype. Include shields in the offhand eligibility set.
    const weaponAffixTypes=new Set(data.affix.filter(a=>/^X2_(?:(?:Fast|Slow|VeryFast)_)?Weapon_Damage_/.test(a.key))
        .flatMap(a=>a.itemType));
    const primary=unique(data.affix.filter(a=>/^S04_CoreStat_/.test(a.key)&&list(a.charType).includes(char)));
    const gemTypes=new Map();
    // Bare S16 D4Gem slugs identify a family only. Client group 73 has
    // four distinct tiers, including a tier with the unqualified name.
    const splinters=new Map([
        ["splinter-of-the-black-soulstone","BlackSoulStone"],["splinter-of-damnation","Skarn"],
        ["splinter-of-anguish","Andariel"],["splinter-of-pain","Duriel"],
        ["splinter-of-lies","Belial"],["splinter-of-hellfire","NaKrul"]
    ]);
    for(const [slug,family] of splinters) {
        if([1,2,3,4].every(i=>catalog.byName(73,"S15_SoulSplinter_"+family+"_0"+i))) gemTypes.set(slug,slug);
    }
    for(const row of list(data.gem)) {
        const type=/^Item_Gem_([A-Za-z]+)_\d+$/.exec(row.key)?.[1];
        if(type) gemTypes.set(type.toLowerCase(),type);
    }
    function affix(id,tempered,item,explicits,slot) {
        if(!id) return;
        let label=text(id).replace(/^ranks-to-/,"to-").replace(/-multipler$/,"-multiplier")
            .replace("-restore-x-primary-resource","-restore-primary-resource");
        if(label==="primary-core-stat"&&primary) label=data.en.affixes[primary.key];
        if(label==="to-imbuements-skills") label="to-imbuement-skills";
        if(label==="attacks-reduce-evades-cooldown") label="attacks-reduce-evades-cooldown-by-second";
        if(tempered&&/^trap-expertise-traps-arm-(x-seconds-)?faster$/.test(label))
            label="trap-expertise-traps-arm-second-faster";
        // 74542 AffixDefinition eAttribute 473 is Weapon_Damage_Min.
        const minDamage=label==="weapon-damage-min";
        if(minDamage) label="weapon-damage";
        // Both manuals use the same stat. Require a unique tempered row eligible on this slot.
        if(label==="barbarian-motion-movement-speed"&&char==="Barbarian"&&tempered) label="movement-speed";
        const rows=list(affixes.get(norm(label))).filter(r=>r.tempered===tempered&&
            (!minDamage||list(r.attributes).some(a=>a.id===473)));
        // Unique items can guarantee explicit affixes outside normal slot rules (Stone of Jordan).
        const fixed=unique(rows.filter(r=>explicits.includes(r.key)));
        if(fixed) return fixed;
        let types=item.itemType?[item.itemType]:item.itemTypes;
        if(!types&&(slot===5||slot===12)) {
            types=[...weaponAffixTypes];
            if(slot===12) types.push("Shield","Amazon_Shield","ShieldHTH");
        }
        // Each recipe has three distinct Affix records, with no shared
        // gbidAffixFamily. These two S16 slugs carry no tier or roll.
        const tiers=tempered && (
            id==="aura-innovation-arbiter-duration"?[2485221,2485224,2485227]:
            id==="elemental-surge-night-lucky-hit-up-to-a-40-chance-to-deal-x-poison-damage"?[1938955,1940099,1936580]:
            null);
        if(tiers) {
            const candidates=tiers.map(n=>data.sno[n]);
            const allowed=data.affix.some(r=>r.id===tiers[2] && r.key===candidates[2] &&
                r.tempered && r.charType?.includes(char) && types?.some(t=>r.itemType?.includes(t)));
            if(allowed && tiers.every((n,i)=>data.group[n]===104 && candidates[i]?.endsWith("_Tier"+(i+1))))
                return {tempered:true,candidates};
            return;
        }
        const matches=rows.filter(r=>(tempered||r.key==="X2_Evade_Attack_Reset"||r.key==="X2_LifePerHit_2H"||
            (r.id===2517794 && r.key==="S11_BarrierGeneration" && r.attributes?.[0]?.id===1229)||
            /^(?:S04_|X2_(?:DamageType_|SkillRankBonus_|(?:Fast_|Slow_|VeryFast_)?Weapon_Damage_|(?!Transfiguration_).+_Greater$))/.test(r.key))&&
            (!types||!list(r.itemType).length||types.some(t=>r.itemType.includes(t))));
        // A shared attribute template does not imply a shared numeric range.
        const first=matches[0];
        if(!item.itemType&&types&&matches.length>1&&Number.isInteger(first.family)&&first.descTpl&&
            matches.every(x=>x.family===first.family&&x.descTpl===first.descTpl))
            return {family:first.family,candidates:matches.map(x=>x.key)};
        return unique(matches);
    }
    // 74542 AffixDefinition. DamageType uses eAttribute 255 with an
    // element parameter, while ranks to all skills uses attribute 1160.
    const transfigured=new Map([
        ["shadow-shadow-damage",[2497330,255,5]],
        ["venomous-poison-damage",[2497328,255,4]],
        ["shocking-lightning-damage",[2497326,255,2]],
        ["incinerating-fire-damage",[2497312,255,1]],
        ["all-skills",[2481661,1160,undefined]]
    ]);
    function transfiguredKey(slug,item) {
        const match=transfigured.get(slug);
        if(!match)return;
        const [id,attribute,param]=match;
        const row=unique(data.affix.filter(a=>a.id===id && a.transfigured && a.key===data.sno[id]));
        if(!row?.charType.includes(char) || !row.attributes.some(a=>a.id===attribute && a.param===param))return;
        const types=item.itemType?[item.itemType]:item.itemTypes;
        if(types?.length && types.every(t=>row.itemType.includes(t)))return row.key;
    }
    function loadout(builder) {
        const gear={},charms=[];
        for(const entry of list(builder?.slots)) {
            const slug=text(entry?.gameSlotSlug),g=entry?.gameEntity;
            if(!g) continue;
            const title=text(g.title)||text(g.slug),m=g.modifiers||{};
            if(g.type==="charms"||g.type==="seals") {
                const seal=g.type==="seals",number=seal?0:Number(slug.match(/charm-([1-6])$/)?.[1]);
                if(!Number.isInteger(number)){warn("护身符槽位未匹配");continue;}
                // 74542 affix 2609197 adds a slot. Six equipped charms cannot identify the base seal.
                const generic=seal&&g.slug==="new-seal"&&g.entity?.__typename==="D4Seal"&&text(g.entity.rarity);
                if(generic)warn("封印只有品质和词缀，无法确认具体物品");
                charms[number]=talisman(title,seal,m,generic);
                continue;
            }
            // Legacy seasonal selections can remain in a current-season build.
            // Keep these in genericBuilder, separate from inventory slots.
            if(["chaosPerks","divineGifts","triadPowers"].includes(g.type)) continue;
            const slot=slots.get(slug);
            if(slot==null||gear[slot]){warn("装备部位未匹配或重复");continue;}
            const aspect=g.type==="aspects";
            const type=unique(weaponTypes[slot]||[])||(aspect?implicitWeapon(slot,m):undefined);
            const item=equipment(slot,aspect?null:title,aspect?title:null,type);
            if(aspect && !item.itemType && !list(m.implicitStats).some(Boolean)) item.itemType=null;
            if(!item.itemType&&weaponTypes[slot]) item.itemTypes=weaponTypes[slot];
            const explicits=aspect?[]:list(data.uniqueItem?.find(x=>x.key===item.key)?.explicits);
            if(!item.name||item.name==="装备") item.name=title;
            const masterworks=[...list(m.gearStats),...list(m.temperingStats)].filter(a=>a?.isMasterwork===true);
            for(const field of ["gearStats","temperingStats"]) {
                for(const a of list(m[field]).filter(Boolean)) {
                    // Several unique effects, runewords and extra affixes share the same English label.
                    const tempered=field==="temperingStats";
                    const row=affix(a.id,tempered,item,explicits,slot);
                    if(!row){warn("部分词缀未能唯一对应客户端记录");continue;}
                    const mod=row.key?{name:row.key}:row;
                    if(typeof a.isGreater==="boolean") mod.greater=a.isGreater;
                    if(a.isMasterwork===true&&masterworks.length===1) mod.critLevel=1;
                    item.mods.push(mod);
                }
            }
            const sockets=list(m.socketStats);
            // A bare gem name does not specify any of the client's nine ranks.
            // Keep the exact placement in raw instead of manufacturing empty slots.
            const bare=sockets.map(s=>s?.type==="gems"?gemTypes.get(text(s.slug).toLowerCase())||null:null);
            if(bare.some(Boolean)) item.gemTypes=bare;
            const mapped=sockets.map((s,i)=>s&&!bare[i]?socket(s.slug):null);
            item.sockets=mapped.some(Boolean)?mapped:[];
            const extra=list(m.kulleanTransfiguredStats).filter(Boolean);
            if(extra.length===1) {
                const id=text(extra[0].id);
                let aspect=catalog.lookup(data.aspect,id,data.en?.aspects);
                // 74542 Aspect 2582878 points to affix 2582877 for both classes.
                if(!aspect && id==="earthstrikers-aspect-rogue" && char==="Rogue") {
                    aspect=unique(data.aspect.filter(a=>a.id===2582877 && a.char?.includes(char) &&
                        norm(data.en?.aspects?.[a.key])==="earthstrikersaspect"));
                }
                if(aspect) {
                    item.transfiguredAspect=aspect.key;
                    item.transfiguredAspectName=aspect.name;
                    item.transfiguredAspectType=aspect.aspectType;
                }else warn("嬗变威能未匹配");
            }else if(extra.length>1)warn("多个嬗变威能仅保留原值");
            const effects=list(m.horadricStats).filter(Boolean);
            if(effects.length===1) item.horadric=horadric(effects[0].id);
            for(const stat of list(m.transfiguredStats).filter(Boolean)){
                const key=transfiguredKey(stat.id,item);
                if(!key) warn("嬗变词缀未匹配");
                else if(!item.mods.some(mod=>mod.name===key)) item.mods.push({name:key});
            }
            if((extra.length&&!item.transfiguredAspect)||(effects.length&&!item.horadric))
                warn("特殊装备属性仅保留原值");
            gear[slot]=item;
        }
        return {gear,charms};
    }
    function points(tree) {
        const skill={},skillOrder=[];
        let complete=true;
        for(const entry of list(tree?.skills)) {
            const s=c.skill(entry?.skill?.slug);
            const remove=entry?.actionType==="REFUND",k=c.reward(s);
            if(!k||!c.keys.has(k)||!remove&&entry.actionType!=="ACTIVATE"){
                complete=false;continue;
            }
            const rank=(skill[k]||0)+(remove?-1:1);
            if(rank<0){complete=false;continue;}
            skill[k]=rank;
            skillOrder.push({id:s.mod==null?s.id:k,rank,...(remove?{remove:true}:{})});
        }
        if(!complete) warn("部分技能或撤点操作未确认，保留原始路径");
        return {skill,skillOrder:complete?skillOrder:undefined};
    }
    function route(p) {
        const out={},boards=new Map();
        let resolved=true;
        const configured=new Set();
        const prefix=char.toLowerCase()+"-";
        const strip=slug=>text(slug).replace(new RegExp("^"+prefix,"i"),"");
        for(const [index,b] of list(p?.boards).entries()) {
            const slug=text(b?.board?.slug),name=strip(slug);
            const id=unique(Object.keys(c.boards).filter(k=>name==="starter-board"?/_0+$/.test(k):norm(data.en?.boards?.[k])===norm(name)));
            if(!id||out[id]||!Number.isSafeInteger(b.rotation)||b.rotation%90||!Number.isInteger(b.x)||!Number.isInteger(b.y)){
                resolved=false;warn("巅峰盘名称、位置或旋转未匹配");continue;
            }
            boards.set(slug,id);
            // Board positions use row, column. Node slugs use one-based column, row.
            // Some boards retain accumulated turns (e.g. 540 degrees in Shadow Rogue).
            const target=out[id]={index,x:b.y,y:b.x,rotate:((b.rotation/90)%4+4)%4,data:[],glyph:{},glyphRank:{}};
            if(b.glyph?.slug) {
                configured.add(id);
                const at=c.boards[id].data.flatMap(line=>line.split(",")).indexOf("Generic_Socket");
                c.glyph(id,target,at,strip(b.glyph.slug),b.glyphLevel);
                if(!Object.keys(target.glyph).length) resolved=false;
            }
        }
        for(const n of list(p?.nodes)) {
            const m=/^(.+)-x(\d+)-y(\d+)$/.exec(text(n?.slug));
            const id=m&&boards.get(m[1]);
            if(id) configured.add(id);
            if(!id||+m[2]<1||+m[2]>21||+m[3]<1||+m[3]>21){resolved=false;warn("巅峰节点所属盘或坐标未确认");continue;}
            const key=c.cell(id,(+m[3]-1)*21+(+m[2]-1));
            if(key) out[id].data.push(key);
            else resolved=false;
        }
        // An empty starter is part of the site's editor scaffold. A default
        // glyphLevel without a glyph is not a selection. Keep raw input intact.
        for(const id of Object.keys(out)) if(!configured.has(id)) delete out[id];
        // Mobalytics omits gate cells. Both rotated paths must actually reach the
        // shared edge. Adjacency alone does not establish a connection.
        function endpoint(id,dx,dy) {
            const b=out[id];
            for(let i=0;i<b.rotate;i++) [dx,dy]=[dy,-dx];
            const row=10+10*dy,col=10+10*dx;
            const inner=(row-dy)+"_"+(col-dx)+"_";
            if(!b.data.some(k=>k.startsWith(inner))) return;
            const edge=row+"_"+col+"_Generic_Gate";
            if(c.boards[id].data[row].split(",")[col]==="Generic_Gate") return edge;
        }
        // A final board can have disjoint paths. Require a unique entrance
        // for each component even when allowing diagonals and occupied sockets.
        function needsAllEntrances(board,pairs) {
            if(!resolved || pairs.length<2) return false;
            const cellIndex=key=>{
                const [r,c]=key.split("_").map(Number);
                return r*21+c;
            };
            const left=new Set([...board.data,...Object.keys(board.glyph)].map(cellIndex));
            const entrances=new Set(pairs.map(pair=>cellIndex(pair.dest)));
            if(entrances.size!==pairs.length) return false;
            for(const gate of entrances) left.add(gate);
            while(left.size) {
                const pending=[left.values().next().value];
                left.delete(pending[0]);
                let count=0;
                for(const cell of pending) {
                    if(entrances.has(cell)) count++;
                    for(const dr of [-1,0,1]) for(const dc of [-1,0,1]) {
                        if(cell%21+dc<0 || cell%21+dc>20) continue;
                        const next=cell+dr*21+dc;
                        if(left.delete(next)) pending.push(next);
                    }
                }
                if(count!==1) return false;
            }
            return true;
        }
        const placed=[],total=Object.keys(out).length;
        for(const [id,b] of Object.entries(out)) {
            const pairs=[];
            for(const parent of placed) {
                const x=b.x-out[parent].x,y=b.y-out[parent].y;
                if(Math.abs(x)+Math.abs(y)!==1) {
                    continue;
                }
                const src=endpoint(parent,x,y),dest=endpoint(id,-x,-y);
                if(src&&dest) pairs.push({parent,src,dest});
            }
            if(pairs.length===1 || (placed.length+1===total && needsAllEntrances(b,pairs))) {
                if(pairs.length===1) b.parent=pairs[0].parent;
                else b.connections=pairs.map(({parent})=>({parent,direction:[b.x-out[parent].x,b.y-out[parent].y]}));
                for(const {parent,src,dest} of pairs) {
                    if(!out[parent].data.includes(src)) out[parent].data.push(src);
                    if(!b.data.includes(dest)) b.data.push(dest);
                }
            } else if(placed.length) warn("巅峰盘的连接点未确认");
            placed.push(id);
        }
        return out;
    }
    function warplan(p) {
        const out={},trees=new Map(Object.entries({"tree-of-whispers":"Whispers","nightmare-dungeons":"NightmareDungeons",
            helltide:"Helltide","the-undercity":"Undercity","lair-bosses":"BossLair","infernal-hordes":"InfernalHordes","the-pit":"Pit",
            "war-plan-tactics":"General","tyraels-boons":"Seasonal_General"}));
        for(const t of list(p?.warplanTrees)) {
            const branch="Warplans_"+trees.get(t?.warplanTree?.slug);
            const names=data.warNames?.[branch];
            if(!names){warn("战争计划分支未识别");continue;}
            const nodes=out[branch]={};
            for(const n of list(t.warplanNodes)) {
                const slug=branch==="Warplans_General"?text(n?.slug).replace(/^war-plan-tactics-/,""):n?.slug;
                const row=unique(Object.entries(names).filter(([en])=>norm(en)===norm(slug)));
                if(!row){
                    warn(branch==="Warplans_Undercity"&&n?.slug==="pathfinder"
                        ?"库拉斯特地下城 · Pathfinder 在 74542 已无同名节点，保留原始选择"
                        :"战争计划节点未匹配 · "+text(n?.slug).slice(0,80));
                    continue;
                }
                const id=row[1]; nodes[id]=(nodes[id]||0)+1;
            }
        }
        return out;
    }
    function hiredChoices(mer) {
        // Shadow Rogue records both Subo's and Raheir's trees. Only the hired
        // member contributes ranks. Preserve both histories in raw.mercenary.
        const en=data.en?.mercenary;
        const owner=slug=>unique(list(en?.mecenaries).filter(m=>norm(m.name)===norm(text(slug).split("-")[0])))?.key;
        const primary=owner(mer?.primaryMercenary?.slug),support=owner(mer?.reinforcementMercenary?.slug);
        if(!primary||!support||!Array.isArray(mer?.skillTree)) return mer?.skillTree;
        return mer.skillTree.filter(step=>{
            const row=unique(list(en.skills).filter(s=>norm(s.name)===norm(step?.skill?.slug)));
            return !row||row.char!==support||data.group?.[row.id]!==29||data.sno?.[row.id]!==row.key;
        });
    }
    function actionName(skill) {
        // The source describes Laalish as a rankless Greater Demon summon.
        // 74542 has a single matching command skill, outside the player skill tree.
        if(char==="Warlock"&&skill?.slug==="summon-laalish"&&skill.classSlug==="warlock"&&
            skill.section?.id==="warlock-greater-demons"&&skill.name==="Summon Laalish"&&skill.maxRank===0) {
            const s=c.skill("Command Laalish");
            if(s?.id===2471034&&s.active&&data.group[s.id]===29&&data.sno[s.id]==="Warlock_Command_Mastermind_Demon"&&
                ["Greater Demon","Abyss","Soul Shard Command"].every(t=>s.engTags?.includes(t))) return s.key;
        }
        return skill?.slug;
    }
    function convert(v,i) {
        const variantId=String(v.id??i);
        const learned=points(v.skillTree);
        const assigned=v.assignedSkills,mer=v.mercenary;
        const equipSkills=[];
        for(const entry of list(assigned?.skills)) {
            const pos=entry?.position;
            if(!Number.isInteger(pos)||pos<1||pos>6||equipSkills[pos-1]){warn("技能栏槽位未确认");continue;}
            const item=c.equipped(actionName(entry.skill)||entry.slug,learned.skill);
            const arsenal={"bludgeoning-weapon":"blunt","slashing-weapon":"slash","dual-wield":"dual"};
            if(item&&Object.hasOwn(arsenal,entry.weaponArsenalSlot?.slug)) {
                const choice=arsenal[entry.weaponArsenalSlot.slug];
                const skill=unique(data.skills.filter(s=>s.char===char&&s.key===item.key&&data.group[s.id]===29));
                if(char==="Barbarian"&&list(skill?.arsenalOptions).includes(choice)){
                    item.arsenal=choice;
                    item.arsenalOptions=skill.arsenalOptions;
                }else warn("技能武器分配未确认");
            }
            equipSkills[pos-1]=item;
        }
        let expertise;
        if(char==="Sorcerer") expertise=list(assigned?.enchantments).map(e=>c.equipped(e?.skill?.slug||e?.slug)?.key);
        if(char==="Barbarian"&&list(assigned?.expertise).length) {
            expertise=assigned.expertise.map(e=>unique(list(data.expertise).filter(a=>a.char===char&&
                norm(a.key)===norm("Barbarian_WeaponExpertise_"+(e?.slug==="polearm"?"2HPolearm":e?.slug))))?.key);
            if(expertise.some(x=>!x)) warn("职业专精未匹配");
            expertise=expertise.filter(Boolean);
        }
        const source=raw(v,fields);
        if(typeof build.lootFilter==="string") source.lootFilter=build.lootFilter;
        return {name:titles.get(variantId)||text(v.name)||"方案 "+(i+1),variantId,raw:source,...learned,
            ...loadout(v.genericBuilder),equipSkills,expertise,paragon:route(v.paragon),warplan:warplan(v.warPlan),
            mercenary:mercenary(mer?.primaryMercenary?.slug,mer?.reinforcementMercenary?.slug,mer?.skill?.slug,
                mer?.opportunity?.opportunity?.slug,hiredChoices(mer),mer?.opportunity?.skill?.slug,char)};
    }
    // The document's no-variant-id can be a blank scaffold (Ball Lightning)
    // or contain a separate war plan (Dread Claws). Never infer inheritance.
    const plans=[],supplement=[];
    function emptyAssignments(assigned) {
        return !assigned || Object.entries(assigned).every(([key,value])=>value==null ||
            (key==="boons" && Array.isArray(value) && value.every(b=>b?.value===null)));
    }
    for(const v of variants) {
        // Named links such as ENDGAME PLANNER can also be empty shells.
        const scaffold=v.id==="no-variant-id" || (v.genericBuilder?.slots===null && Array.isArray(v.assignedSkills?.boons));
        if(scaffold&&variants.length>1&&!v.skillTree&&emptyAssignments(v.assignedSkills)&&!v.paragon&&!v.mercenary&&
           !list(v.genericBuilder?.slots).length&&!list(v.customTrees?.values).length&&!list(v.customBuilders?.values).length&&
           !list(v.equipmentPriorityList).length&&!list(v.talismansPriorityList).length) {
            if(list(v.warPlan?.warplanTrees).length) {
                if(v.id==="no-variant-id") supplement.push(v);
                else plans.push(v);
            }
        } else plans.push(v);
    }
    const converted=plans.map(convert);
    for(const v of supplement) {
        const row=convert(v,converted.length);
        if(!titles.get(row.variantId)&&!text(v.name)) row.name="战争计划";
        converted.push(row);
    }
    return {char,title:text(build.name)||text(document.title)||doc.title,season:season?Number(season[1]):null,
        variants:converted,issues:[...issues]};
})
