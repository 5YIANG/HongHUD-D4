(function webCatalog({doc,data}) {
    const list = x => Array.isArray(x) ? x : [];
    const text = x => typeof x === "string" ? x.trim() : "";
    const norm = x => text(x).toLowerCase().replace(/[^a-z0-9]/g,"");
    const unique = rows => rows.length === 1 ? rows[0] : undefined;
    const issues = new Set();
    const warn = issue => issues.add(issue);
    // Keep authored choices and explicit nulls. Do not cache account, rich text or remote assets.
    const raw = (v,fields) => JSON.parse(JSON.stringify(Object.fromEntries(fields
        .filter(k=>Object.hasOwn(v,k)).map(k=>[k,v[k]])), (k,value) =>
        /^(?:description|notes?|body|content|author|account|user|comments?|html|__proto__|constructor|prototype)$|url$/i.test(k) ? undefined : value));
    async function wait(read) {
        const end=Date.now()+22000;
        do {
            const result=read();
            if(result) return result;
            if(!doc.readyState || doc.readyState==="complete" && !doc.querySelector?.("#challenge-running, #challenge-form, [src*='challenges.cloudflare.com']")) break;
            await new Promise(resolve=>setTimeout(resolve,250));
        } while(Date.now()<end);
        throw Error("公开构筑尚未加载，或网站需要验证");
    }
    const names = new Map();
    for(const [id,key] of Object.entries(data.sno||{})) {
        const index=data.group?.[id]+":"+norm(key);
        names.set(index,names.has(index)?null:key);
    }
    const byName = (g,key)=>names.get(g+":"+norm(key));
    function lookup(rows,id,english={}) {
        const key=norm(id);
        if(!key) return;
        const records=list(rows);
        return unique(records.filter(x=>norm(x.key)===key)) ??
            unique(records.filter(x=>norm(x.engName)===key||norm(english[x.key])===key));
    }
    function socket(id) {
        if(!id) return null;
        const r=lookup(data.rune,id), g=lookup(data.gem,"Item_"+id) || lookup(data.gem,id);
        const e=r||g;
        if(e) return {type:r?"rune":"gem",key:e.key,icon:e.icon};
        warn("未识别的镶嵌物或宝石等级");
        return null;
    }
    function charm(id,seal) {
        if(!id) return null;
        const row=lookup(data.talisman?.[seal?"seal":"charm"],id);
        if(!row){warn("神符或封印标识未匹配");return null;}
        return {key:row.key,type:row.type,icon:row.icon,mods:[]};
    }
    function equipment(slot,itemKey,aspectKey,type) {
        const item=lookup(data.uniqueItem,itemKey,data.en?.items);
        const aspect=lookup(data.aspect,aspectKey,data.en?.aspects);
        const itemType=item?.equipType||type||["Helm","ChestArmor","Gloves","Legs","Boots",null,null,null,"Amulet","Ring","Ring"][slot];
        if(!itemType && (itemKey || !aspectKey)) warn("武器类型待确认");
        if(!item&&!aspect) warn("部分装备或威能仅保留原始标识");
        return {
            type:item?"uniqueItem":"legendary",key:item?.key||aspect?.key||String(slot),
            itemType,name:item?.name||aspect?.name||text(itemKey)||text(aspectKey)||"装备",
            aspectType:aspect?.aspectType,mods:[]
        };
    }
    function forClass(char) {
        const skills=list(data.skills).filter(row=>row.char===char);
        const tree=list(data.skilltree?.[char]?.nodes);
        const skillIndex=new Map();
        const add=(name,value)=>{
            const k=norm(name);
            if(k) skillIndex.set(k,skillIndex.has(k)&&skillIndex.get(k)!==value?null:value);
        };
        for(const s of skills) {
            add(s.engName,s);add(s.key,s);add(data.sno?.[s.id],s);
            for(const m of list(s.mods)) {
                if(!m.engName||!s.engName) continue;
                const v={...s,mod:m.id};
                add(s.engName+"-"+m.engName,v);add(m.engName+"-"+s.engName,v);
            }
        }
        const skill=name=>skillIndex.get(norm(name))||skillIndex.get(norm(char+name));
        const reward=n=>n?.id!=null?n.id+(n.mod==null?"":"_"+n.mod):undefined;
        const keys=new Set(tree.map(n=>reward(n.reward)).filter(Boolean));
        function equipped(name,points) {
            if(!name) return null;
            const s=skill(name);
            if(!s || s.mod!=null){warn("技能栏存在未匹配技能");return null;}
            return {key:s.key,icon:s.icon,rank:points?.[s.id],
                mods:list(s.mods).filter(m=>points?.[s.id+"_"+m.id]>0).map(m=>m.engName)};
        }
        const boards=data.paragon?.[char]?.board||{};
        function cell(board,i) {
            const r=Math.floor(i/21),c=i%21;
            const name=Number.isInteger(i)&&i>=0&&i<441&&boards[board]?.data?.[r]?.split(",")[c];
            if(!name){warn("巅峰盘坐标未确认");return;}
            return r+"_"+c+"_"+name;
        }
        function glyph(board,g,slot,id,level) {
            const socket=cell(board,slot);
            if(!socket?.endsWith("_Generic_Socket")){warn("雕文插槽未确认");return;}
            const glyphs=data.paragon?.[char]?.glyph||{};
            const labels=data.en?.glyphsByClass?.[char]??data.en?.glyphs;
            const match=unique(Object.keys(glyphs).filter(k=>norm(k)===norm(id)||norm(labels?.[k])===norm(id)));
            if(!match){warn("雕文标识未确认");return;}
            g.glyph[socket]=match;
            if(Number.isInteger(level)) g.glyphRank[socket]=level;
        }
        return {skills,tree,keys,skill,reward,equipped,boards,cell,glyph};
    }
    const classes=Object.keys(data.skilltree||{});
    function mercenary(primaryId,supportId,action,trigger,choices,triggerSkill,char,hiredNodes) {
        const en=data.en?.mercenary;
        const member=id=>unique(list(en?.mecenaries).filter(m=>norm(m.name)===norm(text(id).split("-")[0])))?.key;
        const primary=member(primaryId),reinforcement=member(supportId);
        if(!primaryId&&!supportId) return;
        const nodes=list(data.mercenary?.skillTree);
        const resolve=(owner,id,active)=>{
            const s=owner&&id&&unique(list(en?.skills).filter(s=>s.char===owner&&norm(s.name)===norm(id)));
            if(s&&(!active||s.active)&&data.group?.[s.id]===29&&data.sno?.[s.id]===s.key&&
                unique(nodes.filter(n=>n.mercenary===owner&&n.key===s.key&&!n.no_interact))) return s.key;
        };
        const skill=resolve(reinforcement,action,true);
        let opportunity;
        if(triggerSkill&&!trigger) {
            // opportunity.skill belongs to the player. The reinforcement's own skill is action.
            const api=forClass(char),s=api.skill(triggerSkill);
            const power=data.sno?.[s?.id];
            if(power&&s?.active&&s.mod==null&&data.group?.[s.id]===29&&
                unique(api.tree.filter(n=>n.reward?.id===s.id&&n.reward.power===power&&n.reward.mod==null)))
                opportunity=power;
        } else if(!triggerSkill&&norm(trigger)==="injured") {
            opportunity=list(data.mercenary?.opportunity).find(o=>o.key==="Opportunity_Cast_When_Health_Low")?.key;
        } else if(!triggerSkill&&norm(trigger)) {
            const match=unique(list(en?.opportunity).filter(o=>norm(text(o.desc).replace(/\{[^}]*\}/g,""))===norm(trigger)));
            if(match&&list(data.mercenary?.opportunity).some(o=>o.key===match.key)) opportunity=match.key;
        }
        const spentMap={};
        // InfinityBuilds S16 barbarian-fL8P6vVSqI: verified by the selected node tooltips.
        // These IDs are neither SkillKit dwIDs nor the local skillTree IDs.
        const subo={17:"Wire Trap",11:"Ready At Hand",14:"Cover Fire",9:"Opening Fire"};
        for(const id of list(hiredNodes)) {
            const key=primary==="Mercenary_BountyHunter"&&Number.isInteger(id)&&resolve(primary,subo[id],false);
            if(key) spentMap[key]=1;
            else warn("佣兵技能节点未确认");
        }
        for(const step of list(choices)) {
            const key=resolve(primary,step?.skill?.slug,false);
            const rank=(spentMap[key]||0)+(step?.actionType==="REFUND"?-1:1);
            if(key&&rank>=0&&["ACTIVATE","REFUND"].includes(step.actionType)) spentMap[key]=rank;
            else warn("佣兵技能节点未确认");
        }
        if(Object.values(spentMap).some(Boolean)) for(const n of nodes)
            if(n.mercenary===primary&&n.no_interact&&n.active_rank) spentMap[n.key]=n.active_rank;
        if((primaryId&&!primary)||(supportId&&!reinforcement)||(action&&!skill))
            warn("佣兵分支编号或触发条件需核对");
        if(supportId&&!opportunity&&(trigger||triggerSkill)) warn("援兵触发条件未确认");
        return {primary,reinforcement,skill,opportunity,spentMap};
    }
    const classOf=id=>classes.find(c=>norm(c)===norm(id));
    return {data,classes,classOf,forClass,byName,lookup,socket,charm,equipment,mercenary,
        wait,issues,warn,raw,list,text,norm,unique};
})
