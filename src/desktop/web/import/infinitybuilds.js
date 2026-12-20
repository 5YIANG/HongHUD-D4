(async function infinitybuilds({url,doc,catalog}) {
    const {data,wait,warn,issues,text,norm,list,lookup,byName,raw,classOf,forClass,equipment,socket,charm,mercenary}=catalog;
    // Flight rows can span script elements. Read only JSON strings and never evaluate the page.
    const slug=decodeURIComponent(new URL(url).pathname.split("/").filter(Boolean).at(-1));
    function extract() {
        const parts=[];
        for(const script of doc.querySelectorAll("script")) {
            const m=/^\s*self\.__next_f\.push\((\[[\s\S]*\])\)\s*;?\s*$/.exec(script.textContent);
            if(!m) continue;
            try {
                const [kind,value]=JSON.parse(m[1]);
                if(kind===1&&typeof value==="string") parts.push(value);
            } catch {}
        }
        for(const line of parts.join("").split("\n")) {
            if(!line.includes('"variants"')) continue;
            const offset=line.search(/"build"\s*:\s*\{/);
            if(offset<0) continue;
            const start=line.indexOf("{",offset);
            let quoted=false,depth=0;
            for(let j=start;j<line.length;j++) {
                const ch=line[j];
                if(quoted&&ch==="\\"){j++;continue;}
                if(ch==='"') quoted=!quoted;
                if(quoted) continue;
                if(ch==="{") depth++;
                if(ch!=="}"||--depth!==0) continue;
                try {
                    const b=JSON.parse(line.slice(start,j+1));
                    if(!list(b.variants).length) break;
                    if(b.shareSlug&&b.shareSlug!==slug&&!b.shareSlug.endsWith("-"+slug)&&!slug.endsWith("-"+b.shareSlug)) break;
                    return b;
                } catch {break;}
            }
        }
    }
    const build=await wait(extract);
    const char=classOf(build.classId);
    if(!char) throw Error("InfinityBuilds 职业未识别");
    const c=forClass(char);
    const fields=["id","name","gear","skillIcons","paperdollRunes","mechanic","skills","paragon","mercenary",
        "talisman","warplan","primeEvil","gearPriority","talismanPriority","stats","lootFilterCode"];
    const slots=new Map(Object.entries({helm:0,chest:1,gloves:2,pants:3,boots:4,amulet:8,ring1:9,ring2:10,
        ...(char==="Barbarian"?{weapon:5,mainhand:6,offhandWeapon:13,twoHander:12}:
            char==="Rogue"?{weapon:5,mainhand:12,offhandWeapon:13}:{weapon:5,mainhand:5,offhandWeapon:12,offhand:12,twoHander:5})}));
    function itemId(id) {
        return byName(73,text(id).replace(/^item-/,"").replace(/-itm$/,""));
    }
    function affixId(id) {
        return byName(104,text(id).replace(/^affix-/,""));
    }
    function aspectId(id) {
        const aspect=byName(128,text(id).replace(/^aspect-/,"").replace(/-asp$/,""));
        const sno=data.aspectAffixes?.[aspect];
        if(data.group[sno]===104) return "Affix_"+data.sno[sno];
        if(id) warn("威能未匹配");
    }
    // InfinityBuilds stores displayed percentages. Only invert an explicit
    // catalog multiplier, never infer a scale from the size of the number.
    const percentages=new Set([...list(data.affix),...list(data.talisman?.affixes?.charm),
        ...list(data.talisman?.affixes?.seal)].filter(row=>/\{value\d*\}\s*\*\s*100\b/i.test(row.descTpl))
        .map(row=>row.key));
    const roll=(name,value)=>percentages.has(name)?value/100:value;
    function gear(source) {
        const out={};
        // InfinityBuilds can mirror the same two-handed weapon into offhand
        // with only the first socket. Keep both source records for inspection.
        const main=list(source).find(g=>g?.slot==="weapon");
        function mirror(g) {
            if(g?.slot!=="offhand" || !main?.itemId || main.itemId!==g.itemId ||
                !["Polearm","Quarterstaff","Scythe2H","Sword2H"].includes(data.itemTypes?.[itemId(main.itemId)])) return false;
            if(main.sockets?.length!==2 || g.sockets?.length!==1 || !g.sockets[0] ||
                main.sockets[0]!==g.sockets[0]) return false;
            return Object.keys({...main,...g}).every(k=>k==="slot" || k==="sockets" ||
                JSON.stringify(main[k])===JSON.stringify(g[k]));
        }
        for(const g of list(source)) {
            if(mirror(g)) continue;
            const slot=slots.get(g?.slot);
            if(slot==null || out[slot]) {warn("装备部位未匹配或重复");continue;}
            const base=itemId(g.itemId);
            if(base&&base===data.legacyUnique?.key&&!data.uniqueItem.some(r=>r.key===base))
                data.uniqueItem=[...data.uniqueItem,data.legacyUnique];
            const item=equipment(slot,base,aspectId(g.aspectId),data.itemTypes?.[base]);
            if(!base&&g.itemId) warn("物品标识未匹配");
            if(g.kind==="mythic") item.mythic=true;
            if(item.key===String(slot)) {
                item.name=text(g.itemName)||item.name;
                if(g.aspectId) item.key=aspectId(g.aspectId)||item.key;
                else if(base&&["unique","mythic"].includes(g.kind)) {
                    item.type="uniqueItem";
                    item.key=base;
                }
            }
            if(Number.isInteger(g.masterworkLevel)&&g.masterworkLevel>=0&&g.masterworkLevel<=25) item.quality=g.masterworkLevel;
            for(const a of list(g.affixes)) {
                if(!a||a.removed) continue;
                const name=affixId(a.affixId);
                if(!name){warn("装备词缀未匹配");continue;}
                const mod={name};
                if(Number.isFinite(a.value)) mod.value=roll(name,a.value);
                if(typeof a.greater==="boolean") mod.greater=a.greater;
                // swapped can occur on several affixes and does not identify an enchantment.
                if(a.affixId===g.masterworkFinalAffixId&&g.affixes.filter(v=>!v?.removed&&v?.affixId===a.affixId).length===1) mod.critLevel=1;
                item.mods.push(mod);
            }
            if(g.horadricAffix?.affixId) {
                const key=affixId(g.horadricAffix.affixId);
                const effect=list(data.talisman?.horadric?.affixes).find(a=>a.key===key);
                const slots=effect?.slots;
                if(key&&slots?.length===1&&Number.isFinite(g.horadricAffix.value)&&slots[0].multiplier>0)
                    item.horadric={key,rolls:[g.horadricAffix.value/slots[0].multiplier]};
                else if(effect?.kind==="setCount"&&effect.attributes?.[0]?.noScaling&&effect.attributes[0].value===g.horadricAffix.value)
                    item.horadric={key,rolls:[g.horadricAffix.value]};
                else warn("赫拉迪姆属性未匹配");
            }
            const trans=list(g.transfigurationAspectIds).filter(Boolean);
            if(trans.length===1) {
                item.transfiguredAspect=aspectId(trans[0]);
                const aspect=lookup(data.aspect,item.transfiguredAspect);
                item.transfiguredAspectName=aspect?.name;
                item.transfiguredAspectType=aspect?.aspectType;
                if(!aspect) warn("嬗变威能未匹配");
            }
            if(trans.length>1) warn("多个嬗变威能仅保留原值");
            item.sockets=list(g.sockets).map(id=>id?socket(itemId(id)||id):null);
            out[slot]=item;
        }
        return out;
    }
    function points(skills) {
        const skill={},skillOrder=[],counts={};
        function key(id) {
            const m=/^([a-z]+)::skill-(\d+)$/i.exec(text(id));
            const n=m&&classOf(m[1])===char&&c.tree.find(n=>n.id===Number(m[2]));
            return c.reward(n?.reward);
        }
        for(const [id,value] of Object.entries(skills?.skills||{})) {
            const k=key(id);
            if(k&&Number.isInteger(value)&&value>=0) skill[k]=value;
            else warn("技能节点或等级未确认");
        }
        for(const op of list(skills?.levelingPath)) {
            const remove=text(op).startsWith("-");
            const k=key(text(op).replace(/^-/,""));
            const rank=(counts[k]||0)+(remove?-1:1);
            if(!k||rank<0) {warn("技能加点步骤无法回放");return {skill};}
            counts[k]=rank;
            skillOrder.push({id:k.includes("_")?k:Number(k),rank,...(remove?{remove:true}:{})});
        }
        if(skillOrder.length && Object.keys({...counts,...skill}).some(k=>(counts[k]||0)!==(skill[k]||0))) {
            warn("加点顺序与最终技能等级不符，仅展示最终配点");
            return {skill};
        }
        return {skill,skillOrder};
    }
    function route(p) {
        const out={};
        const idOf=new Map(Object.keys(c.boards).map(k=>[norm(k),k]));
        const board=k=>idOf.get(norm(text(k).split("::")[1]));
        const root=Object.keys(c.boards).find(b=>/_0+$/.test(b));
        if(!root||!list(p?.activeNodes).length) return out;
        const add=(id,x,y,rotate,parent)=>out[id]={data:[],glyph:{},glyphRank:{},x,y,rotate,parent,index:Object.keys(out).length};
        if(p.activeNodes.some(n=>board(n)===root)) add(root,0,0,0);
        // Gate IDs in slots and activeNodes are already in world orientation.
        // Other active nodes, including the socket, use native board coordinates.
        const gates=new Set([10,210,230,430]);
        function nativeIndex(i,rot) {
            if(!gates.has(i)) return i;
            let x=i%21,y=Math.floor(i/21);
            for(let t=0;t<rot;t++) [x,y]=[y,20-x];
            return y*21+x;
        }
        const pending=[];
        for(const s of list(p.slots)) {
            const id=board(s?.boardId);
            if(!s || id===root) continue;
            // Free placements carry a cell origin, not an implicit attachment.
            // Keep the board and let projection check the actually selected gates.
            if(id && !out[id] && s.parentGateId==null && s.selfGateId==null &&
                [0,1,2,3].includes(s.rotation) &&
                [s.originX,s.originY].every(n=>Number.isSafeInteger(n)&&n%21===0) &&
                p.activeNodes.some(n=>board(n)===id)) {
                add(id,s.originX/21,s.originY/21,s.rotation).freePlacement=true;
            } else pending.push(s);
        }
        for(let pass=0;pending.length&&pass<=list(p.slots).length;pass++) {
            const s=pending.find(s=>out[board(s.parentGateId)]);
            if(!s) break;
            pending.splice(pending.indexOf(s),1);
            const id=board(s.boardId),parent=board(s.parentGateId),prev=out[parent],rot=s.rotation;
            const from=Number(s.parentGateId.split("::")[2]),to=Number(text(s.selfGateId).split("::")[2]);
            if(!id||out[id]||id!==board(s.selfGateId)||![0,1,2,3].includes(rot)||
                !gates.has(from)||!gates.has(to)||from+to!==440||
                !c.cell(parent,nativeIndex(from,prev.rotate))?.endsWith("_Generic_Gate")||
                !c.cell(id,nativeIndex(to,rot))?.endsWith("_Generic_Gate")) {
                warn("巅峰盘接门不明确");continue;
            }
            const x=(from%21-10)/10,y=(Math.floor(from/21)-10)/10;
            add(id,prev.x+x,prev.y+y,rot,parent);
        }
        if(pending.length) warn("巅峰盘连接未匹配");
        for(const n of p.activeNodes) {
            const id=board(n),cell=c.cell(id,nativeIndex(Number(text(n).split("::")[2]),out[id]?.rotate));
            if(cell&&out[id]) out[id].data.push(cell);
            else warn("巅峰节点未匹配");
        }
        for(const [n,g] of Object.entries(p.glyphs||{})) {
            const id=board(n),name=byName(111,text(g).split("::")[1]);
            const base=name?.replace(/^Rare_(\d{3})_.+$/,"ParagonGlyph_$1");
            // 74542 group 111, Rare_050_Dexterity_Side (1028237), is keyed
            // ParagonGlyph_050_Druid in the class-specific display directory.
            const keys=data.paragon?.[char]?.glyph||{};
            const glyph=base&&(Object.hasOwn(keys,base)?base:
                Object.hasOwn(keys,base+"_"+char)?base+"_"+char:undefined);
            if(out[id]&&glyph) c.glyph(id,out[id],Number(n.split("::")[2]),glyph);
            else warn("雕文未匹配");
        }
        return out;
    }
    function warplan(source) {
        const out={};
        for(const [key,ids] of Object.entries(source?.trees||{})) {
            const branch="Warplans_"+(key==="NMD"?"NightmareDungeons":key==="SeasonalGeneral"?"Seasonal_General":key);
            const tree=list(data.warplan).find(b=>b.key===branch);
            if(!tree||!Array.isArray(ids)){warn("战争计划分支未确认");continue;}
            const nodes=out[branch]={};
            for(const id of ids) {
                if(Number.isInteger(id)&&tree.nodes.some(n=>n.id===id)) nodes[id]=(nodes[id]||0)+1;
                else warn("战争计划节点未匹配");
            }
        }
        return out;
    }
    function expertise(m) {
        if(!m||m==="$undefined") return;
        const power=id=>byName(29,text(id).replace(/\.pow$/,""));
        if(char==="Sorcerer"&&m.type==="sorcerer-enchantments") {
            return [m.slot1,m.slot2].filter(Boolean).map(id=>{
                const key=power(id);
                if(key?.startsWith("Sorcerer_Enchantment_"))
                    return c.equipped(key.replace("_Enchantment_","_"))?.key;
                warn("职业机制仅保留原始配置");
            }).filter(Boolean);
        }
        let entries;
        if(char==="Barbarian"&&m.type==="barbarian-expertise") entries=[m.expertiseId];
        if(char==="Rogue"&&m.type==="rogue-specialization") entries=[m.specId];
        if(char==="Necromancer"&&m.type==="necromancer-book") entries=[m.warriors,m.mages,m.golem];
        if(char==="Druid"&&m.type==="druid-spirit-boons") {
            entries=[...list(m.deer),...list(m.eagle),...list(m.snake),...list(m.wolf)];
            if(m.bondedBoon&&!entries.includes(m.bondedBoon)) entries.push(m.bondedBoon);
        }
        if(!entries) {warn("职业机制仅保留原始配置");return;}
        const valid=new Set(list(data.expertise).filter(e=>e.char===char).map(e=>e.key));
        return entries.filter(Boolean).map(id=>{
            const key=power(id);
            if(valid.has(key)) return key;
            // Rogue's directory keys include the group name; the Power file does not.
            if(char==="Rogue"&&valid.has("Power_"+key)) return "Power_"+key;
            warn("职业机制仅保留原始配置");
        }).filter(Boolean);
    }
    function talismans(t) {
        if(!t||t==="$undefined") return [];
        function entry(id,kind,affixes,values,greater) {
            const row=charm(itemId(id)||id,kind==="seal");
            if(!row) return null;
            for(const [i,k] of list(affixes).entries()) {
                if(!k) continue;
                const name=affixId(k);
                if(!name||!list(data.talisman?.affixes?.[kind]).some(a=>a.key===name)){
                    warn("护身符词缀标识未确认");continue;
                }
                const mod={name};
                if(Number.isFinite(values?.[i])) mod.value=roll(name,values[i]);
                if(typeof greater?.[i]==="boolean") mod.greater=greater[i];
                row.mods.push(mod);
            }
            return row;
        }
        return [entry(t.seal,"seal",t.sealAffixes,t.sealAffixValues,t.sealAffixGreater),
            ...list(t.charms).map((k,i)=>entry(k,"charm",t.charmAffixes?.[i],t.charmAffixValues?.[i],t.charmAffixGreater?.[i]))];
    }
    const variants=build.variants.map((v,i)=>{
        const tal=v.talisman,mer=v.mercenary;
        const learned=points(v.skills);
        return {name:text(v.name)||"方案 "+(i+1),variantId:String(v.id??i),raw:raw(v,fields),
            ...learned,gear:gear(v.gear),equipSkills:list(v.skillIcons).map(s=>c.equipped(s,learned.skill)),
            expertise:expertise(v.mechanic),charms:talismans(tal),paragon:route(v.paragon),warplan:warplan(v.warplan),
            mercenary:mercenary(mer?.hired,mer?.reinforcement,mer?.reinforcementSkill,
                mer?.reinforcementTrigger==="Skill Cast"?undefined:mer?.reinforcementTrigger,
                undefined,mer?.reinforcementTrigger==="Skill Cast"?mer.reinforcementTriggerSkill:undefined,char,mer?.hiredNodes)};
    });
    return {title:text(build.title)||slug,char,season:parseInt(build.season,10)||null,variants,issues:[...issues]};
})
