(async function d4builds(ctx) {
    const url = new URL(ctx.url);
    const slug = /^\/builds\/([a-z0-9_-]{1,160})\/?$/i.exec(url.pathname)?.[1];
    if (!slug || !/^https:\/\/(?:www\.)?d4builds\.gg$/.test(url.origin) || url.username || url.password)
        throw Error("D4Builds 构筑链接无效");
    const uuid = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i;
    const data = ctx.data;
    const issues = new Set();
    const array = x => Array.isArray(x) ? x : [];
    const norm = x => typeof x === "string" ? x.trim().toLowerCase().replace(/[’']/g,"").replace(/[\s_-]+/g,"") : "";
    function index(entries) {
        const map = new Map();
        for (const [label,value] of entries) {
            const key = norm(label);
            if (key) map.set(key,map.has(key) && map.get(key)!==value ? null : value);
        }
        return label => map.get(norm(label));
    }
    async function read(address, json=true) {
        const response = await ctx.fetch(address,{credentials:"omit",redirect:"error",signal:AbortSignal.timeout(12000)});
        if (!response.ok) throw Error("D4Builds 读取失败 · "+response.status);
        return json ? response.json() : response.text();
    }
    let id = slug, seo;
    if (!uuid.test(id)) {
        seo = (await read(url.origin+"/page-data/builds/"+slug+"/page-data.json")).result?.pageContext;
        id = seo?.seoId;
        if (!uuid.test(id)) throw Error("D4Builds 未找到公开配装编号");
    }
    const doc = await read("https://firestore.googleapis.com/v1/projects/d4builds-a3254/databases/(default)/documents/builds/"+id);
    function unpack(value,depth=0) {
        if (depth>24 || !value || typeof value!=="object") throw Error("D4Builds 数据格式错误");
        if (value.mapValue) return Object.fromEntries(Object.entries(value.mapValue.fields??{}).map(([k,v])=>[k,unpack(v,depth+1)]));
        if (value.arrayValue) return array(value.arrayValue.values).map(v=>unpack(v,depth+1));
        if ("integerValue" in value) return Number(value.integerValue);
        return value.stringValue ?? value.booleanValue ?? value.doubleValue ?? value.timestampValue ?? null;
    }
    if (!doc.fields) throw Error("D4Builds 未返回公开配装");
    const root = unpack({mapValue:doc});
    const source = [root,...array(root.variants)];
    const char = root.class;
    if (!char || !Object.hasOwn(data.skilltree,char) || source.length>256 || source.some(v=>!v || (v.class && v.class!==char)))
        throw Error("D4Builds 职业或变体异常");
    // The public planner publishes its own id-ordered tables in a transport
    // encoding. Never evaluate scripts or use array positions in SkillKit.
    async function catalog(file) {
        const raw = (await read(url.origin+"/data/"+file+".json",false)).trim();
        if (/^[\[{]/.test(raw)) return JSON.parse(raw);
        const alphabet = "9f2KpL8xQmRvYwDnHgU3cB0Zs7jTaOe6FMiWlNqSoV5kCdPt4JhGAuIrbXzEy1/+";
        const plain = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        const bytes = atob(raw.replace(/[a-zA-Z0-9+/]/g,c=>plain[alphabet.indexOf(c)]));
        const mask = [77,55,97,120,33,105,109,85];
        return JSON.parse(new TextDecoder().decode(Uint8Array.from(bytes,(c,i)=>c.charCodeAt(0)^mask[i%8])));
    }
    const branches = {
        "War Plan Tactics":["tactics","General"], Whispers:["whispers","Whispers"],
        "Nightmare Dungeons":["dungeons","NightmareDungeons"], Helltides:["helltides","Helltide"],
        Undercity:["undercity","Undercity"], "Boss Lairs":["bosses","BossLair"],
        "Infernal Hordes":["hordes","InfernalHordes"], Pits:["pits","Pit"],
        "Tyrael's Boons":["tyraels-boons","Seasonal_General"]
    };
    const suffix = v=>Number(v.season??root.season)>=16 ? "-ptr" : "";
    const needed = new Set();
    for (const v of source) {
        if (v.skillTree) needed.add("skill-trees"+suffix(v));
        for (const [k,encoded] of Object.entries(v.warplans??{}))
            if (encoded && Object.hasOwn(branches,k)) needed.add("skilltree-"+branches[k][0]+suffix(v));
    }
    const tables = new Map();
    await Promise.all([...needed].map(async k=>{
        try { tables.set(k,await catalog(k)); }
        catch { issues.add("D4Builds 目录不可用 · "+k); }
    }));
    const skills = array(data.skills).filter(s=>s.char===char);
    // D4Builds skills-ptr.json names the Valloch command "Summon Vollach".
    const bySkill = index(skills.flatMap(s=>char==="Warlock" && s.engName==="Command Valloch"
        ? [[s.engName,s],["Summon Vollach",s]] : [[s.engName,s]]));
    const allowed = new Set(data.skilltree[char].nodes.filter(n=>n.reward?.id)
        .map(({reward:r})=>String(r.id)+(r.mod==null?"":"_"+r.mod)));
    const labelMap = [];
    for (const s of skills) {
        labelMap.push([s.engName,String(s.id)]);
        for (const m of array(s.mods)) if (m.engName) {
            labelMap.push([m.engName+" "+s.engName,s.id+"_"+m.id]);
            if (s.engName==="Nether Step" && m.engName==="Shadow Recall")
                labelMap.push(["Recall Shadows Nether Step",s.id+"_"+m.id]);
        }
    }
    const byLabel = index(labelMap);
    function ranks(encoded,rows,warn) {
        // Both trees can omit trailing zeros. Paladin also skips a node ID.
        // Read the planner's explicit id - 1 and reject nonzero gaps.
        const ids=new Map(array(rows).map(n=>[n?.id,n]));
        if (typeof encoded!=="string" || !ids.size || ids.size!==rows.length ||
            !/^[0-9a-z]+$/i.test(encoded) || !rows.every(n=>Number.isSafeInteger(n?.id) && n.id>0) ||
            !rows.some(n=>n.id>=encoded.length)) {
            warn("位置目录不匹配");
            return [];
        }
        return Array.from(encoded).flatMap((c,i)=>{
            const points=parseInt(c,36);
            if (!points) return [];
            const n=ids.get(i+1);
            if (n?.type!=="skill" || points>n.total_rank) { warn("节点等级异常"); return []; }
            return [[n,points]];
        });
    }
    function skillTree(v,warn) {
        const skill={}, skillOrder=[], totals={};
        const rows=tables.get("skill-trees"+suffix(v))?.[char];
        const nodes=new Map(array(rows).map(n=>[n?.id,n]));
        if (v.skillTree) for (const [node,points] of ranks(v.skillTree,rows,warn)) {
            const parent=nodes.get(node.pre_req?.[0]);
            const base=parent?.type==="connector" ? nodes.get(parent.pre_req?.[0]) : null;
            const key=byLabel(base ? node.name+" "+base.name : node.name);
            if (key && allowed.has(key) && !Object.hasOwn(skill,key)) skill[key]=points;
            else warn("技能未映射 · "+node.name);
        }
        for (const label of array(v.levelingOrder)) {
            const key=byLabel(label);
            if (!key || !allowed.has(key)) {warn("技能顺序未完整映射"); skillOrder.length=0;break;}
            totals[key]=(totals[key]||0)+1;
            skillOrder.push({id:key.includes("_")?key:Number(key),rank:totals[key]});
        }
        if (skillOrder.length) {
            if (!v.skillTree) Object.assign(skill,totals);
            if (Object.keys({...totals,...skill}).some(k=>skill[k]!==totals[k])) {
                skillOrder.length=0;
                warn("技能顺序与终点不一致");
            }
        }
        return {skill,skillOrder,equipSkills:array(v.skills).map((name,i)=>{
            const s=bySkill(name);
            if (!s) {if(name) warn("技能栏未映射 · "+name); return null;}
            const arsenal=new Map([["Dual-Wield Weapon 1","dual"],["Dual-Wield Weapon 2","dual"],
                ["Bludgeoning Weapon","blunt"],["Slashing Weapon","slash"]]).get(v.arsenals?.[i]);
            const mods=array(s.mods).filter(m=>skill[s.id+"_"+m.id]>0).map(m=>m.engName);
            return {key:s.key,rank:skill[s.id],icon:s.icon,arsenal:arsenal??null,mods};
        })};
    }
    function warplans(v,warn) {
        const out={};
        for (const [name,str] of Object.entries(v.warplans??{})) {
            if (!str || /^0+$/.test(str)) continue;
            if (!Object.hasOwn(branches,name)) {warn("战争计划分支未知");continue;}
            const [file,part]=branches[name],key="Warplans_"+part;
            const branch=data.warplan?.find(x=>x.key===key);
            const find=index([...Object.entries(data.warNames?.[key]??{}).map(([k,id])=>[k,Number(id)]),
                ...array(branch?.nodes).map(n=>[n.engName,n.id])]);
            const rows=tables.get("skilltree-"+file+suffix(v));
            const picks={};
            for (const [n,points] of ranks(str,rows,warn)) {
                const dwID=find(n.name);
                const node=branch?.nodes.find(b=>b.id===dwID);
                if (!node) warn("战争计划未映射 · "+name+"/"+n.name);
                else if (points>node.ranks) warn("战争计划等级超出目录 · "+name+"/"+n.name+" ("+points+"/"+node.ranks+")");
                else picks[dwID]=points;
            }
            if (Object.keys(picks).length) out[key]=picks;
        }
        return out;
    }
    const boards=data.paragon?.[char]?.board??{};
    const boardKey=index(Object.keys(boards).map(key=>[/_0{1,2}$/.test(key)?"Starting Board":data.en.boards[key],key]));
    const glyphNames=data.en.glyphsByClass?.[char]??data.en.glyphs;
    const glyphKey=index(Object.keys(data.paragon?.[char]?.glyph??{}).map(key=>[glyphNames[key],key]));
    function paragon(raw,warn) {
        const out={},placed=[];
        const tiles=array(raw?.selectedTiles);
        for (const board of array(raw?.boards)) {
            const key=boardKey(board.name),grid=boards[key]?.data.map(row=>row.split(","));
            const x=Number(board.x),y=-Number(board.y),rotate=((Number(board.rotation)/90)%4+4)%4;
            if (!grid || out[key] || ![x,y,rotate].every(Number.isInteger)) {
                warn("巅峰盘未映射 · "+board.name);continue;
            }
            const b={index:placed.length,x,y,rotate,data:[],glyph:{},glyphRank:{}};
            out[key]=b;
            placed.push({key,b,grid,name:norm(board.name)});
            if (board.glyph) {
                const glyph=glyphKey(board.glyph);
                const socket=grid.flat().indexOf("Generic_Socket");
                if (glyph && socket>=0) {
                    const cell=Math.floor(socket/21)+"_"+socket%21+"_Generic_Socket";
                    b.glyph[cell]=glyph;
                    if (board.glyphLevel!=null) b.glyphRank[cell]=Number(board.glyphLevel);
                } else warn("雕文未映射 · "+board.glyph);
            }
        }
        const visits=new Map();
        for (const [step,tile] of tiles.entries()) {
            const match=/^(.+)_r(\d{1,2})c(\d{1,2})$/i.exec(tile);
            const found=match && placed.find(p=>p.name===norm(match[1]));
            if (!found) {warn("巅峰节点所属盘未知");continue;}
            const row=Number(match[2])-1,col=Number(match[3])-1;
            const node=found.grid[row]?.[col];
            if (node) {
                found.b.data.push(row+"_"+col+"_"+node);
                found.firstStep??=step;
                visits.set(step,{board:found,row,col});
            }
            else warn("巅峰节点位置未确认");
        }
        // D4Builds does not include the gate cells in selectedTiles. Resolve
        // a connection only when both interior path ends touch matching gates.
        function gate({b,grid},dx,dy) {
            for (let i=0;i<b.rotate;i++) [dx,dy]=[dy,-dx];
            const r=10+dy*10,c=10+dx*10;
            if (grid[r]?.[c]==="Generic_Gate" && b.data.some(k=>k.startsWith((r-dy)+"_"+(c-dx)+"_")))
                return r+"_"+c+"_Generic_Gate";
        }
        const touches=(visit,board,cell)=>{
            if (visit?.board!==board) return false;
            const [r,c]=cell.split("_").map(Number);
            return visit.row===r+Math.sign(10-r) && visit.col===c+Math.sign(10-c);
        };
        placed.forEach((p,i)=>{
            if (!i) return;
            const links=[];
            for (const prev of placed.slice(0,i)) {
                const dx=p.b.x-prev.b.x,dy=p.b.y-prev.b.y;
                if (Math.abs(dx)+Math.abs(dy)!==1) continue;
                const from=gate(prev,dx,dy),to=gate(p,-dx,-dy);
                if (from && to) links.push({prev,from,to});
            }
            // A route can return to an earlier board. For multiple adjacent
            // paths, require an explicit consecutive crossing into the first
            // tile of the new board, without skipping any source entries.
            const candidates=links.length<=1 ? links : links.filter(({prev,from,to})=>
                touches(visits.get(p.firstStep-1),prev,from) && touches(visits.get(p.firstStep),p,to));
            if (candidates.length!==1) {warn("巅峰盘接门未确认");return;}
            const {prev,from,to}=candidates[0];
            p.b.parent=prev.key;
            if (!prev.b.data.includes(from)) prev.b.data.push(from);
            if (!p.b.data.includes(to)) p.b.data.push(to);
        });
        return out;
    }
    const slots={Helm:0,"Chest Armor":1,Gloves:2,Pants:3,Boots:4,Weapon:5,Amulet:8,
        "Ring 1":9,"Ring 2":10,Offhand:12,Shield:12,"Ranged Weapon":5,"Bludgeoning Weapon":5,
        "Slashing Weapon":12,"Dual-Wield Weapon 1":char==="Rogue"?12:6,"Dual-Wield Weapon 2":13};
    const bodyTypes=["Helm","ChestArmor","Gloves","Legs","Boots",null,null,null,"Amulet","Ring","Ring"];
    const item=index(array(data.uniqueItem).filter(x=>!x.char?.length||x.char.includes(char)||x.char.includes("Generic"))
        .map(x=>[data.en.items[x.key],x]));
    const aspect=index(array(data.aspect).map(x=>[data.en.aspects[x.key],x]));
    const rune=index(array(data.rune).map(x=>[x.engName,x]));
    const gemTypes=new Map();
    for (const row of array(data.gem)) {
        const type=/^Item_Gem_([A-Za-z]+)_\d+$/.exec(row.key)?.[1];
        if (type) gemTypes.set(type.toLowerCase(),type);
    }
    const charm=index([...array(data.talisman?.charm),...array(data.talisman?.seal)].map(x=>[x.engName,x]));
    const compatible=r=>data.group[r.id]===104 && data.sno[r.id]===r.key &&
        (!r.charType?.length||r.charType.includes(char)||r.charType.includes("Generic"));
    function horadric(label,warn) {
        if(!label)return;
        const count=/^\+1 Set count to (.+)$/i.exec(label);
        const keys=char==="Sorcerer"?{
            "Tal Rasha's Threefold Way: Mana when a Mastery Skill is Triggered":"Talisman_SealAffix_Set_Sorcerer_04_PlusManaWhenCastingMasterySkill",
            "Ranks to Ball Lightning":"Talisman_SealAffix_Set_Sorcerer_04_BallLightningRanks",
            "Damage":"Talisman_SealAffix_Set_Sorcerer_04_AllDamage"
        }:{};
        const rows=array(data.talisman?.horadric?.affixes).filter(r=>compatible(r)&&
            (!r.classes?.length||r.classes.includes(char))&&(count?
                r.kind==="setCount"&&r.attributes?.[0]?.value===1&&data.talisman.itemSets?.[r.setKey]?.engName===count[1]:
                r.key===keys[label]));
        if(rows.length===1)return {key:rows[0].key};
        warn("赫拉迪姆属性未确认 · "+label);
    }
    function relics(v,warn){
        const discount="Reduces the number of Charms needed for Set bonuses by 1 (to a minimum of 2)";
        const sealStats=array(v.seal?.value);
        const seal=sealStats.includes(discount)?data.talisman.seal.find(s=>s.id===2622269&&s.key==="Talisman_Seal_MythicUnique_03"):null;
        const stats={
            "Lightning Resistance":"Talisman_Charm_Resistance_Single_Lightning",
            "Fire Resistance":"Talisman_Charm_Resistance_Single_Fire",
            "Cold Resistance":"Talisman_Charm_Resistance_Single_Cold",
            "Poison Resistance":"Talisman_Charm_Resistance_Single_Poison",
            "Shock Skills":"Talisman_Charm_SkillRankBonus_Sorc_Category_Shock",
            "Critical Strike Damage":"Talisman_SealAffix_Normal_CritDamage",
            "+1 Charm Slot":"Talisman_SealAffix_AdditionalCharmSlot",
            "Shock Skill Damage":"Talisman_SealAffix_Set_Sorcerer_03_ShockSkillDamage",
            "Lightning Damage":"Talisman_SealAffix_Set_Sorcerer_03_LightningDamage"
        };
        return [v.seal?.name,...array(v.charms)].map((choice,i)=>{
            const name=choice?.name??choice;
            if(!name)return null;
            const c=i===0&&name==="Seal"?seal:charm(name);
            if(!c)warn("护身符或印记未映射 · "+name);
            if(!c&&i)return null;
            const result=c?{key:c.key,name:c.name,icon:c.icon,type:c.type,mods:[]}:{type:"HoradricSeal",mods:[]};
            for(const label of i?array(v.charmStats?.[i-1]):sealStats){
                if(!label||(!i&&label===discount&&seal))continue;
                if(/^\+1 Set count to /.test(label)){
                    result.horadric=horadric(label,warn);
                    continue;
                }
                const key=stats[label]+(c?.quality==="Magic"?"_MagicOnly":"");
                const row=array(data.talisman.affixes[i?"charm":"seal"]).find(r=>r.key===key&&compatible(r));
                if(row)result.mods.push({name:key});
                else warn("神符或封印词缀未确认 · "+label);
            }
            return result;
        });
    }
    const eligible=array(data.affix).filter(a=>!a.charType?.length || a.charType.includes(char) || a.charType.includes("Generic"));
    const lookups=new Map();
    function modLookup(itemType,unique,tempered) {
        const bucket=JSON.stringify([itemType,unique?.key,tempered]);
        if (!lookups.has(bucket)) {
            // A single UI label can denote a regular roll, transfiguration,
            // runeword, or unique effect. Never choose the first name match.
            const entries=eligible.filter(a=>{
                if (a.tempered!==tempered) return false;
                if (!tempered && unique) return array(unique.explicits).includes(a.key);
                if (!tempered && a.category==null) return false;
                return !itemType || !a.itemType?.length || a.itemType.includes(itemType);
            });
            lookups.set(bucket,index(entries.map(a=>[data.en.affixes[a.key],a.key])));
        }
        return lookups.get(bucket);
    }
    const typeName=index([...new Set(Object.values(data.itemTypes??{}))].map(t=>[t,t]));
    function gear(v,warn) {
        const out={};
        for (const [slot,name] of Object.entries(v.gear??{})) {
            if (!name) continue;
            if (!Object.hasOwn(slots,slot) || out[slots[slot]]) {warn("装备槽位未确认 · "+slot);continue;}
            const unique=item(name),power=aspect(name),row=unique??power;
            if (!row || (unique && power)) {warn("装备未映射 · "+name);continue;}
            const slotId=slots[slot];
            const mods=[];
            const stats=array(v.newStats?.[slot]??v.stats?.[slot]);
            // The S16 Sorcerer planner records the weapon choice among stat labels.
            const wand=char==="Sorcerer" && slot==="Weapon" && !v.gearTypes?.[slot] &&
                stats.includes("Wand") && stats.filter(s=>typeName(s)).length===1;
            const itemType=bodyTypes[slotId]??data.itemTypes?.[unique?.key]??unique?.equipType??
                typeName(v.gearTypes?.[slot])??(wand?typeName("Wand"):undefined);
            // Both flag arrays count empty positions and append the tempering rows.
            const masterworking=array(v.masterworking?.[slot]);
            const upgrades=masterworking.filter(value=>value>0);
            [...stats,...array(v.temperingStats?.[slot])].forEach((label,i)=>{
                if (!label) return;
                const tempered=i>=stats.length;
                if (!tempered && wand && label==="Wand" && itemType==="Wand") return;
                const term=tempered?String(label).replace(/\s*\([^()]+\)\s*$/,""):label;
                // Unique-item cards also contain normal, slot-eligible affixes.
                const fixed=modLookup(itemType,unique,tempered)(term);
                const normal=!tempered&&itemType&&unique?modLookup(itemType,null,false)(term):undefined;
                const rank=term==="Ball Lightning"&&char==="Sorcerer"&&itemType==="Boots"
                    ?modLookup(itemType,null,false)("to Ball Lightning"):undefined;
                const key=fixed&&normal&&fixed!==normal?undefined:fixed??normal??rank;
                if (!key) {warn("装备词缀存在未映射项");return;}
                const greater=v.greaterAffixes?.[slot]?.[i],crit=masterworking[i];
                const m={name:key};
                if (greater===1 || greater===0) m.greater=!!greater;
                if (crit===0 || (crit===1 && upgrades.length===1)) m.critLevel=crit;
                mods.push(m);
            });
            const gems=array(v.newGems?.[slot]);
            const bare=gems.map(s=>typeof s==="string"?gemTypes.get(s.trim().toLowerCase())??null:null);
            const sockets=gems.map((s,i)=>{
                if (!s || bare[i]) return null;
                const r=rune(s);
                if (!r) {warn("宝石等级或插入物未确认");return null;}
                return {key:r.key,icon:r.icon,type:"rune"};
            });
            out[slotId]={type:unique?"uniqueItem":"legendary",name:row.name,key:row.key,
                itemType,mods,sockets:sockets.some(Boolean)?sockets:[],aspectType:power?.aspectType};
            if (bare.some(Boolean)) out[slotId].gemTypes=bare;
            if(v.horadricAffix?.[slot])out[slotId].horadric=horadric(v.horadricAffix[slot],warn);
        }
        return out;
    }
    function mechanics(v,warn) {
        if (char==="Sorcerer") return array(v.enchantments).map(name=>bySkill(name)?.key??null);
        if (char==="Spiritborn" && v.spiritHall) {
            const choices=[];
            for (const [slot,category] of [["Primary","sun"],["Secondary","moon"]]) {
                const name=v.spiritHall[slot];
                if (!name) continue;
                const entry=array(data.expertise).find(e=>e.char===char && e.category===category &&
                    e.key===String(name).toLowerCase()+"_"+category);
                if (entry) choices.push(entry.key);
                else warn("灵殿未映射 · "+slot);
            }
            return choices;
        }
        if (char==="Warlock" && v.soulShards) {
            const selected=Object.entries(v.soulShards).filter(([,picks])=>array(picks).length);
            if (!selected.length) return;
            const [shard,fragments]=selected[0];
            // Both catalogs describe the same four-stack Hex echo for this fragment.
            if (selected.length===1 && shard==="Ritualist Shard" && fragments.length===1 &&
                fragments[0]==="Abyssal Fragment") {
                const keys=["Warlock_ClassMechanic_Ritualist","Warlock_ClassMechanic_Ritualist_A"];
                if (keys.every(k=>array(data.expertise).some(e=>e.char===char && e.key===k))) return keys;
            }
        }
        if (char==="Barbarian" && v.expertise) {
            const k="Barbarian_WeaponExpertise_"+(v.expertise==="Polearm"?"2HPolearm":v.expertise.replace(/\s/g,""));
            const entry=data.expertise?.find(e=>norm(e.key)===norm(k));
            if (entry) return [entry.key];
        }
        if (char==="Paladin" && v.oaths) {
            const power=Object.entries(data.sno??{}).find(([id,key])=>data.group[id]===29 && norm(key)===norm("Paladin_Oath_"+v.oaths));
            if (power) return [power[1]];
        }
        if ([v.expertise,v.oaths,v.summons,v.spiritHall,v.soulShards,v.boons,v.specialization].some(x=>Array.isArray(x)?x.some(Boolean):!!x))
            warn("职业机制仅保留来源配置");
    }
    const hires={Subo:"Mercenary_BountyHunter",Raheir:"Mercenary_ShieldBearer",Varyana:"Mercenary_BerserkerCrone",Aldkin:"Mercenary_CursedChild"};
    function mercenary(v,warn) {
        if (!v.mercenary2 && !v.reinforcement2) return;
        const member=name=>typeof name==="string" && Object.hasOwn(hires,name.split(",")[0])?hires[name.split(",")[0]]:undefined;
        const primary=member(v.mercenary2), reinforcement=member(v.reinforcement2);
        const lookup=key=>index(array(data.en.mercenary?.skills).filter(s=>s.char===key)
            .flatMap(s=>s.id===1389926?[[s.name,s.key],["Bastion-v2",s.key]]:[[s.name,s.key]]));
        const skill=lookup(reinforcement)(v.mercenarySkill2);
        const owned=lookup(primary),spentMap={};
        for (const entry of array(v.mercenarySkillTreeFiltered2)) {
            // The planner reads and writes ranks at id - 1. The default
            // perk (Subo's Seeker, id 0) has no spent point in this string.
            if (!Number.isInteger(entry.id) || entry.id<1 || entry.mercenary!==v.mercenary2) continue;
            const rank=Number(v.mercenarySkillTree2?.[entry.id-1]);
            if (!Number.isInteger(rank) || rank<1 || rank>entry.total_rank) continue;
            const key=owned(entry.name);
            if (key) spentMap[key]=rank;
            else warn("雇佣兵技能未确认");
        }
        const trigger=v.mercenaryOpportunity2;
        // The planner's skills-ptr.json lists three Reinforcement triggers
        // alongside the equipped Powers. Match the English effect text.
        const descriptions=new Map([
            ["Skill Cast","Cast when the player casts any skill in combat."],
            ["Injured","Cast when the player becomes Injured."],
            ["Control Impaired","Cast when the player is hit with a Control Impairing Effect."]
        ]);
        const byEffect=index(array(data.en.mercenary?.opportunity)
            .map(o=>[o.desc?.replace(/\{[^}]+\}/g,""),o.key]));
        const id=bySkill(trigger)?.id;
        const opportunity=descriptions.has(trigger)?byEffect(descriptions.get(trigger)):
            id && data.group?.[id]===29 ? data.sno?.[id] : undefined;
        if (!primary || !skill || (trigger && !opportunity)) warn("佣兵触发条件或配置未完整映射");
        return {primary,reinforcement,skill,opportunity,spentMap};
    }
    const fields=new Set(("name variantName class season index order dropdownOrder gear gearTypes newStats stats "+
        "temperingStats masterworking greaterAffixes horadricAffix newGems gems craftedMythic charms charmStats "+
        "seal sealStats mythicCharms skillTree skills leveling levelingOrder specialConnectors arsenals expertise "+
        "oaths soulShards enchantments spiritHall boons specialization summons paragon warplans warplanLeveling "+
        "warplanLevelingOrder mercenary2 mercenarySkillTree2 mercenarySkillTreeFiltered2 reinforcement2 "+
        "mercenarySkill2 mercenaryOpportunity2 elixirs primeEvilPower bloodiedAffixes bloodiedAffixesGAMW "+
        "divineGifts bossPowers sanctification chaosPerks hearts vampPowers witchPowers horadricSpells catalystPair "+
        "governingStones tuningStones").split(" "));
    const variants=source.map((v,i)=>{
        const warn=msg=>issues.add("方案 "+(i+1)+" · "+msg);
        const raw=Object.fromEntries(Object.entries(v).filter(([k])=>fields.has(k)));
        const charms=relics(v,warn);
        return {variantId:String(i),name:v.variantName||v.name||"方案 "+(i+1),raw,
            ...skillTree(v,warn),expertise:mechanics(v,warn),gear:gear(v,warn),charms,
            paragon:paragon(v.paragon,warn),warplan:warplans(v,warn),mercenary:mercenary(v,warn),
            elixirs:array(v.elixirs).filter(Boolean)};
    });
    return {title:root.name?.trim()||seo?.seoName||root.variantName||slug,char,season:root.season,
        variants,issues:[...issues],revision:doc.updateTime??String(root.lastUpdatedSort??"")};
})
