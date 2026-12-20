(async function maxroll({url, doc, data, fetch}) {
    const input = new URL(url);
    const id = /^\/d4\/planner\/([a-z0-9_-]{1,64})\/?$/i.exec(input.pathname)?.[1];
    if (!id || !["maxroll.gg","www.maxroll.gg"].includes(input.hostname) ||
        input.protocol !== "https:" || input.port || input.username || input.password)
        throw Error("Maxroll 构筑链接无效");
    const endpoint = "https://planners.maxroll.gg/profiles/d4/" + id;
    const text = doc?.querySelector?.("pre")?.textContent || doc?.body?.textContent;
    let result;
    if (text?.trimStart().startsWith("{")) result = JSON.parse(text);
    else {
        const response = await fetch(endpoint, {credentials:"omit", redirect:"error", signal:AbortSignal.timeout(12000)});
        if (!response.ok) throw Error("Maxroll 暂时无法读取此构筑");
        result = await response.json();
    }
    if (result?.id !== id || result.game !== "d4" || result.deleted || !result.data)
        throw Error("Maxroll 配装不存在或编号不符");
    const payload = typeof result.data === "string" ? JSON.parse(result.data) : result.data;
    const {profiles, items = {}} = payload;
    const char = result.class;
    if (!Object.hasOwn(data.skilltree, char) || !Array.isArray(profiles) || !profiles.length || profiles.length > 256)
        throw Error("Maxroll 职业或方案列表无效");
    const season = Number(result.season || payload.season) || null;
    const issues = new Set();
    const list = v => Array.isArray(v) ? v : [];
    const pick = (obj, keys) => Object.fromEntries(keys.split(" ").filter(k=>Object.hasOwn(obj,k)).map(k=>[k,obj[k]]));
    const index = (rows, key) => {
        const map = new Map();
        for (const row of list(rows)) if (row?.[key] != null)
            map.set(row[key], map.has(row[key]) ? null : row);
        return map;
    };
    const tree = data.skilltree[char].nodes;
    const nodes = index(tree, "id"), skills = index(data.skills, "id");
    const byPower = new Map(tree.filter(n=>n.reward?.power && n.reward.mod == null)
        .map(n=>[n.reward.power, skills.get(n.reward.id)]));
    // Class mechanics (e.g. Command Valloch) can grant active skills outside the tree.
    for(const s of skills.values()) {
        if(s?.active && s.char===char && data.group?.[s.id]===29 && data.sno?.[s.id])
            byPower.set(data.sno[s.id],s);
    }
    const classKeys=new Set(list(data.expertise).filter(s=>s.char===char).map(s=>s.key));
    const boards = data.paragon?.[char];
    const glyphIds = new Set(Object.entries(data.group || {}).filter(([,g])=>g===111)
        .map(([id])=>data.sno[id]));
    const unique = index(data.uniqueItem, "key"), aspects = index(data.aspect, "id");
    const gems = index(data.gem, "key"), runes = index(data.rune, "key");
    const affixes = index(data.affix, "id");
    const talisman = data.talisman;
    const extras = index(talisman?.horadric?.affixes, "id");
    const powerKey = r => r.mod == null ? r.id : r.id + "_" + r.mod;
    const v1Slots = Object.assign(Object.create(null),{4:0, 5:1, 7:5, 6:12, 13:2, 14:3, 15:4, 16:9, 17:10, 18:8});
    if (char === "Barbarian") Object.assign(v1Slots, {8:5, 9:12, 11:6, 12:13});
    if (char === "Rogue") Object.assign(v1Slots, {10:5, 11:12, 12:13});
    const fixed = {0:"Helm",1:"ChestArmor",2:"Gloves",3:"Legs",4:"Boots",8:"Amulet",9:"Ring",10:"Ring"};
    // kh52x506: index 4 spends 688 and 690 together. They are exclusive
    // choices in both Helltide and NMD, but adjacent passives in Undercity.
    const branches = ["General","Whispers","NightmareDungeons","Helltide","Undercity","BossLair",
        "InfernalHordes","Pit","Seasonal_General"].map(name=>"Warplans_"+name);

    // Boards are stored in editor order. A child's parent can occur later.
    function route(step, warn) {
        const rows = Array.isArray(step) ? step : list(step?.boards);
        const placed = new Map(), out = Object.create(null);
        for (const b of rows) {
            const grid = boards?.board?.[b?.id]?.data?.flatMap(row=>row.split(","));
            const {x,y} = b?.position || {};
            if (grid?.length !== 441 || !Number.isInteger(x) || !Number.isInteger(y) ||
                ![0,1,2,3].includes(b?.rotation) || placed.has(b.id)) {
                warn("巅峰盘或位置未确认"); continue;
            }
            const gates = new Set(), selected = [];
            const cell = i => Math.floor(i/21) + "_" + (i%21) + "_" + grid[i];
            for (const [k,value] of Object.entries(b.nodes || {})) {
                if (!value) continue;
                const i = Number(k);
                if (!Number.isInteger(i) || !grid[i]) { warn("巅峰选点未匹配"); continue; }
                selected.push(cell(i));
                if (grid[i] === "Generic_Gate") {
                    let r = Math.floor(i/21), c = i%21;
                    for (let turn=0; turn<b.rotation; turn++) [r,c] = [c,20-r];
                    gates.add([c/10-1,r/10-1].join(","));
                }
            }
            const board = {x,y,rotate:b.rotation,data:selected,glyph:{},glyphRank:{}};
            if (b.glyph) {
                const socket = grid.indexOf("Generic_Socket");
                const code = /^Rare_(\d{3})_/.exec(b.glyph)?.[1];
                const base = code ? "ParagonGlyph_" + code : b.glyph;
                const key = Object.hasOwn(boards.glyph || {},base) ? base : base+"_"+char;
                if (socket < 0 || !glyphIds.has(b.glyph) || !Object.hasOwn(boards.glyph || {}, key))
                    warn("雕文未匹配");
                else {
                    board.glyph[cell(socket)] = key;
                    if (b.glyphLevel != null) board.glyphRank[cell(socket)] = b.glyphLevel;
                }
            }
            placed.set(b.id, {board, gates});
        }
        const pending = new Set(placed.keys());
        while (pending.size) {
            const before = pending.size;
            for (const key of pending) {
                const {board, gates} = placed.get(key);
                const parents = Object.keys(out).filter(k=>{
                    const dx = board.x - out[k].x, dy = board.y - out[k].y;
                    return Math.abs(dx)+Math.abs(dy) === 1 && gates.has([-dx,-dy].join(",")) &&
                        placed.get(k).gates.has([dx,dy].join(","));
                });
                if (parents.length === 1) board.parent = parents[0];
                else if (Object.keys(out).length || board.x !== 0 || board.y !== 0) continue;
                board.index = Object.keys(out).length;
                out[key] = board;
                pending.delete(key);
            }
            if (pending.size === before) {
                warn("巅峰盘连接未确认");
                for (const key of pending) out[key] = {...placed.get(key).board,index:Object.keys(out).length};
                break;
            }
        }
        return out;
    }

    function gearFor(profile, raw, warn) {
        const gear = {}, charms = [];
        for (const [slot,ref] of Object.entries(profile.items || {})) {
            if (ref == null) continue;
            const item = /^\d+$/.test(ref) && Object.hasOwn(items,ref) && items[ref];
            if (typeof item?.id !== "string" || !item.id) { warn("装备实例缺失 · " + slot); continue; }
            raw.items[ref] = pick(item,"id power name upgrade mythic sockets implicits explicits tempered aspects legendaryPower horadric");
            const kind = slot === "20" ? "seal" : /^2[1-6]$/.test(slot) ? "charm" : null;
            const catalog = kind ? index(talisman?.affixes?.[kind],"id") : affixes;
            const mods = [];
            // Maxroll's tooltip skips hidden rolls. The item's upgrade is quality,
            // while upgrade on a visible affix marks the single masterwork.
            const visible = [...list(item.explicits), ...list(item.tempered), ...(kind ? list(item.aspects) : [])]
                .filter(a=>a?.hidden!==true);
            const upgrades = visible.filter(a=>a?.upgrade>0);
            for (const a of visible) {
                // Unique powers and intrinsic effects are retained in raw. Never
                // label them as random affixes or collapse multi-value rolls.
                const name = catalog.get(a?.nid)?.key;
                if (!name) {
                    if (data.group?.[a?.nid] !== 104) warn("未知词缀 · " + a?.nid);
                    continue;
                }
                const mod = {name};
                if (a.values?.length===1 && Number.isFinite(a.values[0])) mod.value = a.values[0];
                if (typeof a.greater === "boolean") mod.greater = a.greater;
                if (a.upgrade===0 || (a.upgrade===1 && upgrades.length===1)) mod.critLevel = a.upgrade;
                mods.push(mod);
            }
            const entry = {itemPower:item.power,mods};
            if (Number.isInteger(item.upgrade) && item.upgrade>=0 && item.upgrade<=25) entry.quality=item.upgrade;
            if (item.horadric) {
                const h = extras.get(item.horadric.nid);
                if (h) entry.horadric = {key:h.key,rolls:item.horadric.values};
                else warn("赫拉迪姆词缀未确认");
            }
            if (kind) {
                const c = list(talisman?.[kind]).find(t=>t.key===item.id);
                if (!c) { warn("神符或封印未匹配"); continue; }
                charms[+slot-20] = {...entry,key:c.key,type:c.type,icon:c.icon,itemQuality:c.quality};
                continue;
            }
            const pos = v1Slots[slot];
            if (pos == null || Object.hasOwn(gear,pos)) { warn("装备部位未确认 · " + slot); continue; }
            const u = unique.get(item.id);
            const powers = list(item.aspects ?? (item.legendaryPower ? [item.legendaryPower] : []));
            const a = aspects.get(powers[0]?.nid), extra = aspects.get(powers[1]?.nid);
            if (!u && !a) warn("装备效果未确认 · " + slot);
            if (powers.length > 1 && !extra) warn("嬗变威能未确认");
            const itemType = data.itemTypes?.[item.id] || u?.equipType || fixed[pos];
            if (!itemType) warn("武器类别未确认 · " + slot);
            gear[pos] = {...entry, itemType, name:u?.name || a?.name || item.name || item.id,
                type:u ? "uniqueItem" : "legendary",key:u?.key || a?.key, mythic:item.mythic,
                aspectType:a?.aspectType, transfiguredAspect:extra?.key, transfiguredAspectName:extra?.name,
                transfiguredAspectType:extra?.aspectType, sockets:list(item.sockets).map(k=>{
                    if(Object.hasOwn(data.fakeGems||{},k)){
                        warn("来源使用 SoJFakeGem 占位物，宝石等级未知");
                        return null;
                    }
                    const rune = runes.get(k), s = rune || gems.get("Item_"+k);
                    if (!s) { warn("镶嵌物未确认 · "+k); return {key:k}; }
                    return {key:s.key,icon:s.icon,type:rune?"rune":"gem"};
                })};
            const gemTypes=list(item.sockets).map(k=>Object.hasOwn(data.fakeGems||{},k)?k.slice("SoJ_FakeGem_".length):null);
            if(gemTypes.some(Boolean)){
                gear[pos].gemTypes=gemTypes;
                if(!gear[pos].sockets.some(Boolean))gear[pos].sockets=[];
            }
        }
        return {gear,charms};
    }

    // SkillKit dwID is local to the selected mercenary. The planner omits
    // the automatic starting perk. Only include it when the catalog says so.
    // Client 74542: Mercenary_*.skl arNodes.dwID -> gbidReward ->
    // SkillTreeRewards.gam (547685) tHeader.szName -> snoPower. IDs repeat across kits.
    const mercTrees = {
        Mercenary_BerserkerCrone:{
            547:1484928,548:1484926,549:1484930,550:1484932,551:1475288,552:1484934,
            553:1484938,554:1619677,555:1483451,556:1483521,557:1482903,558:1482901,
            559:1482560,560:1482187,561:1408295,562:1475284,563:1475286,564:1439338
        },
        Mercenary_BountyHunter:{
            547:1578277,548:1578275,549:1578271,550:1578273,551:1578267,552:1578265,
            553:1578263,554:1578261,555:1578259,556:1578257,557:1578255,558:1578225,
            559:1580744,560:1580738,561:1580751,562:1580748,563:1580735,564:1580746
        },
        Mercenary_CursedChild:{
            548:1525668,549:1521907,550:1494843,551:1525670,552:1522203,553:1493968,
            554:1529334,559:1529357,560:1529359,561:1529372,562:1529374,563:1529376,
            564:1529505,565:1529508,566:1529512,567:1529510,568:1529514,569:1529518
        },
        Mercenary_ShieldBearer:{
            481:1294159,483:1404603,489:1401573,542:1450903,552:1456571,555:1458593,
            556:1458607,557:1458685,558:1458775,559:1458750,564:1452355,565:1460102,
            566:1460071,567:1389926,568:1459513,569:1459276,570:1458350,571:1459061
        },
    };
    function mercenary(m, warn) {
        if (!m?.id) return;
        const member = s => s?.replace(/^MercenaryClass_/,"Mercenary_");
        const primary = member(m.id), reinforcement = member(m.support);
        const selected = list(data.mercenary?.skillTree).filter(r=>r.mercenary===primary);
        const spentMap = Object.create(null);
        for (const row of selected) if (row.no_interact && row.active_rank) spentMap[row.key]=row.active_rank;
        const picks = Array.isArray(m.tree) ? m.tree :
            Object.keys(m.tree || {}).filter(n=>m.tree[n]===1);
        for (const n of picks) {
            const id = mercTrees[primary]?.[n], key = data.sno?.[id];
            if (data.group?.[id]===29 && selected.some(row=>row.key===key)) spentMap[key] = 1;
            else warn("佣兵技能未匹配");
        }
        const [action, trigger] = list(m.supportSkills);
        const skill = list(data.mercenary?.skills).find(s=>s.key===action && s.char===reinforcement &&
            s.active && data.group?.[s.id]===29 && data.sno?.[s.id]===action)?.key;
        if (action && !skill) warn("援兵技能未确认");
        let opportunity = list(data.mercenary?.opportunity).find(o=>o.key===trigger)?.key;
        const cast = byPower.get(trigger);
        if (cast?.active && cast.char===char && data.group?.[cast.id]===29 && data.sno?.[cast.id]===trigger)
            opportunity = trigger;
        if (trigger && !opportunity) warn("援兵触发条件仅保留原文");
        return {primary,spentMap,reinforcement,skill,opportunity};
    }

    // Maxroll numbers the visible profiles from one for a visitor.
    const variants = profiles.filter(p=>p && !p.hidden).map((p,i)=>{
        const warn = msg => issues.add("Maxroll 方案 "+(i+1)+" · "+msg);
        if (!p || typeof p !== "object") throw Error("Maxroll 方案格式错误");
        const raw = {profile:pick(p,"name class level worldTier items skillTree skillBar paragon warPlans world elixirs season technique arsenal expertise chaos mercenary enchants oath minionSpec minionUpgrades boons spiritBoons specialization spiritHall soulShards warlockShard warlockFragment"),items:{}};
        if (i===0 && payload.lootFilters?.length) raw.lootFilters = payload.lootFilters;
        const skill = Object.create(null), skillOrder = [];
        function step(s) {
            if (!s?.steps?.length) return;
            const pos = s.position ?? (s.steps.length===1 ? 0 : null);
            if (!Number.isInteger(pos) || !s.steps[pos]) { warn("阶段位置未确认"); return; }
            return s.steps[pos].data;
        }
        const points = step(p.skillTree);
        // Legacy skill maps can reuse a current node ID for a different skill.
        if (points && !Array.isArray(points)) warn("旧版技能树仅保留原文");
        for (const n of list(points)) {
            const reward = nodes.get(n)?.reward;
            if (!reward?.id) { warn("技能节点未匹配"); continue; }
            const key = powerKey(reward);
            skill[key] = (skill[key] || 0) + 1;
            skillOrder.push({id:key,rank:skill[key]});
        }
        const equipSkills = list(p.skillBar).map(power=>{
            if (!power) return null;
            const s = byPower.get(power);
            if (!s) { warn("技能栏未匹配"); return null; }
            return {key:s.key,icon:s.icon,rank:skill[s.id],mods:list(s.mods)
                .filter(m=>skill[s.id+"_"+m.id]).map(m=>m.engName)};
        });
        let expertise = p.technique ? [p.technique] : p.minionUpgrades || (p.oath ? [p.oath] : undefined);
        if(char==="Druid") expertise=p.spiritBoons;
        if(char==="Rogue"&&p.specialization) expertise=[p.specialization];
        if(char==="Warlock") expertise=[p.warlockShard,p.warlockFragment].filter(Boolean);
        if(expertise) expertise=list(expertise).map(key=>{
            if(classKeys.has(key)) return key;
            if(char==="Rogue"&&classKeys.has("Power_"+key)) return "Power_"+key;
            if(key) warn("职业专精未确认");
        }).filter(Boolean);
        if (Array.isArray(p.enchants)) expertise = p.enchants.map(k=>{
            const key = byPower.get(k?.replace("_Enchantment_","_"))?.key;
            if (k && !key) warn("附魔未确认");
            return key;
        }).filter(Boolean);
        const warplan = Object.create(null);
        for (const [j,ids] of list(p.warPlans).entries()) {
            if (!ids?.length) continue;
            const branch = list(data.warplan).find(b=>b.key===branches[j]);
            if (!branch || !Array.isArray(ids) || !ids.every(id=>branch.nodes.some(n=>n.id===id))) {
                warn("战争计划分支未确认"); continue;
            }
            const ranks = warplan[branch.key] = {};
            for (const id of ids) ranks[id] = (ranks[id] || 0) + 1;
        }
        if (p.elixirs?.length) warn("消耗品仅保留原文");
        return {name:p.name || "方案 "+(i+1),variantId:String(i+1),raw,
            ...gearFor(p,raw,warn),skill,skillOrder,equipSkills,expertise,warplan,
            paragon:route(step(p.paragon),warn),mercenary:mercenary(p.mercenary,warn)};
    });
    if (!variants.some(v=>Object.keys(v.gear).length || v.charms.length || Object.keys(v.skill).length ||
        Object.keys(v.paragon).length || Object.keys(v.warplan).length)) throw Error("Maxroll 未找到可用的构筑数据");
    return {title:result.name || id,char,season,variants,issues:[...issues]};
})
