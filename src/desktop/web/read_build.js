(async function readBuild(expected, catalog, progress = false, external = null) {
    if (!external && (location.origin !== "https://www.d2core.com" || location.pathname !== "/d4/planner" ||
        new URL(location.href).searchParams.get("bd") !== expected)) return;
    const encoder = new TextEncoder();
    const post = value => {
        let json = JSON.stringify(value), bytes = encoder.encode(json).length;
        // The native IPC handler rejects messages >= 4 MB. An optional
        // directory must not displace the author's original choices.
        for (const [key,label] of [["mercenaryCatalog","佣兵"],["charmCatalog","护身符"],["gearSockets","装备插孔"]]) {
            if (bytes < 4_000_000 || !value.build?.[key]) continue;
            delete value.build[key];
            value.build.source.issues.push(label+"目录超过导入大小限制");
            json = JSON.stringify(value);
            bytes = encoder.encode(json).length;
        }
        if (bytes >= 4_000_000 && value.build?.classCatalog) {
            delete value.build.classCatalog;
            value.build.source.issues.push("职业机制目录超过导入大小限制");
            json = JSON.stringify(value);
            bytes = encoder.encode(json).length;
        }
        if (bytes >= 4_000_000 && value.build?.gearMods) {
            delete value.build.gearMods;
            value.build.source.issues.push("装备词缀说明超过导入大小限制");
            json = JSON.stringify(value);
            bytes = encoder.encode(json).length;
        }
        if (bytes >= 4_000_000 && value.build?.gearEffects) {
            delete value.build.gearEffects;
            value.build.source.issues.push("装备效果目录超过导入大小限制");
            json = JSON.stringify(value);
            bytes = encoder.encode(json).length;
        }
        window.ipc.postMessage(bytes < 4_000_000 ? json :
            JSON.stringify({error:"配装超过导入大小限制，请选择较小的配装"}));
    };
    const issues = new Set();
    const uint = n => Number.isInteger(n) && n >= 0 && n <= 0xffffffff;
    const hasPosition = n => Number.isFinite(n?.pos?.x) && Number.isFinite(n?.pos?.y);

    // v1 carries the author's structured choices separately from the lossy display
    // projections. Missing and null mean unknown. Never infer a threshold, priority
    // or sequence from a catalog default, object iteration order or a display label.
    const planFields = ["gear", "charms", "skill", "skillOrder", "equipSkills", "expertise",
        "paragon", "warplan", "mercenary", "elixirs", "seasonPower", "seasonpower",
        "bossPower", "construct", "pact", "witch"];
    function variantSource(v, number) {
        const source = {number, name:typeof v.name === "string" ? v.name : null};
        if (external) {
            if (v.variantId != null) source.variantId = String(v.variantId);
            if (v.raw != null) source.raw = v.raw;
        }
        for (const key of planFields) {
            if (Object.hasOwn(v, key)) source[key] = v[key];
        }
        if (Array.isArray(v.filters)) source.filters = v.filters.map(f => ({title:f?.title, config:f?.config}));
        return source;
    }
    // A connection endpoint is an index in this exact node array. Resolve it
    // before dropping any catalog fields. IDs and choice groups are branch-local.
    function warplanBranch(b) {
        if (!b || typeof b.key !== "string" || !b.key || typeof b.name !== "string" || !b.name ||
            b.rulesVersion !== 2 || !uint(b.maxPoints) || !b.maxPoints || !uint(b.icon) || !uint(b.rootIcon) ||
            !Array.isArray(b.nodes) || !Array.isArray(b.connections)) return null;
        const ids = new Set(), nodes = [], edges = [];
        for (const n of b.nodes) {
            if (!uint(n?.id) || ids.has(n.id) || !hasPosition(n) ||
                !["root","joint","passive","choice"].includes(n.type) ||
                (n.name != null && typeof n.name !== "string") ||
                [n.ranks,n.requiredLevel,n.group,n.icon,n.powerId].some(x => x != null && !uint(x)) ||
                (n.noCost != null && typeof n.noCost !== "boolean")) return null;
            if ((n.type === "passive" || n.type === "choice") && (!n.name || !n.ranks)) return null;
            ids.add(n.id);
            const {id,type,name,ranks,requiredLevel,group,noCost,icon,powerId,pos:{x,y}} = n;
            nodes.push({id,type,name,ranks,requiredLevel,group,noCost,icon,powerId,x,y});
        }
        if (nodes.filter(n => n.type === "root").length !== 1 || nodes.length < 2) return null;
        const neighbors = nodes.map(() => new Set());
        for (const link of b.connections) {
            const {node1:from,node2:to,corners} = link ?? {};
            if (!uint(from) || !uint(to) || !nodes[from] || !nodes[to] || from === to || neighbors[from].has(to) ||
                (corners != null && (!Array.isArray(corners) || corners.length))) return null;
            neighbors[from].add(to);
            neighbors[to].add(from);
            edges.push([nodes[from].id,nodes[to].id]);
        }
        // Check the entire layout, never require a complete path in a user's
        // chosen subset or derive a spending order from these undirected edges.
        const seen = new Set([0]);
        for (const i of seen) for (const j of neighbors[i]) seen.add(j);
        if (seen.size !== nodes.length) return null;
        const {key,name,icon,rootIcon,maxPoints,rulesVersion} = b;
        return {key,name,icon,rootIcon,maxPoints,rulesVersion,nodes,edges};
    }
    async function revisionOf(build, variants) {
        if (build._updateTime != null && build._updateTime !== "") return String(build._updateTime);
        const digest = await crypto.subtle.digest("SHA-256", encoder.encode(JSON.stringify(variants)));
        return Array.from(new Uint8Array(digest, 0, 8), byte => byte.toString(16).padStart(2, "0")).join("");
    }

    // The planner also keys the paragon catalog by its full URL. Keep the
    // revision query on fallback downloads, without carrying arbitrary URL data.
    function catalogUrls(urls) {
        const result = {};
        for (const value of Object.values(urls ?? {})) {
            if (typeof value !== "string" || !URL.canParse(value)) continue;
            const url = new URL(value);
            const match = /^\/data\/d4\/\d+\/([A-Za-z]+)_zhCN\.json$/.exec(url.pathname);
            if (!match || url.origin !== "https://cloudstorage.d2core.com" || url.username || url.password) continue;
            for (const key of [...url.searchParams.keys()]) {
                if (key !== "env" && key !== "v") url.searchParams.delete(key);
            }
            url.hash = "";
            result[match[1]] = url.href;
        }
        return result;
    }
    const populated = value => Array.isArray(value) ? value.length > 0 :
        value != null && typeof value === "object" && Object.keys(value).length > 0;
    function cachedDirectory(store, catalogs, kind) {
        // The planner can install an empty array/map before the response arrives.
        return [store.data["zhCN_" + kind], catalogs[kind] && store.data[catalogs[kind]]].find(populated);
    }
    async function waitForPlanner() {
        if (external) {
            const {data, build} = external;
            const rawVariants = build.variants;
            if (!catalog.icons[build.char] || !Array.isArray(rawVariants) || !rawVariants.length ||
                rawVariants.length > 256 || !rawVariants.some(v => planFields.some(k=>populated(v[k]))))
                throw Error("没有可识别的公开构筑，或当前职业尚未支持");
            for (const issue of build.issues || []) issues.add(String(issue));
            const has = k => rawVariants.some(v=>populated(v[k]));
            return {build, rawVariants, catalogs:{},
                store:{data:Object.fromEntries(Object.entries(data).map(([k,v])=>["zhCN_"+k,v]))},
                needsExpertise:has("expertise"),needsSkills:has("skill"),needsBoards:has("paragon"),
                needsAffix:has("gear"),needsWarplan:has("warplan")};
        }
        // Initialization runs before Vue mounts. Hidden WebViews may throttle
        // timers. Reserve 12 s for parallel downloads within the 50 s desktop timeout.
        const deadline = Date.now() + 30000;
        let directoryDeadline, clicked = false;
        for (;;) {
            await new Promise(resolve => setTimeout(resolve, 250));
            // Both the SSR store and the build can be replaced, not just mutated.
            const store = document.querySelector("#app")?.__vue_app__?.config?.globalProperties?.$store?.state?.ssr;
            const build = store?.data?.["d4_build_" + expected]?.data;
            const now = Date.now();
            if (build?.deleted || build?.is_public === false) throw Error("配装未公开或已删除");
            if (!build || typeof build.char !== "string" || !build.char) {
                if (now >= deadline) throw Error("未能读取公开配装或职业");
                continue;
            }
            if (build.is_public !== true) {
                if (now >= deadline) throw Error("配装未公开或已删除");
                continue;
            }
            const legacy = [build.gear, build.skill, build.paragon, build.warplan].some(populated);
            const rawVariants = !build.variants?.length && legacy ? [build] : build.variants;
            // Keep sparse variants in place, but never promote a list of headings
            // to the last complete cache when no plan has arrived.
            if (!Array.isArray(rawVariants) || rawVariants.length > 256 ||
                rawVariants.some(v => !v || typeof v !== "object" || Array.isArray(v)) ||
                !rawVariants.some(v => planFields.some(k => populated(v[k])) || (Array.isArray(v.filters) && v.filters.length))) {
                if (now >= deadline) throw Error("变体数据无效或未加载完成");
                continue;
            }
            const catalogs = catalogUrls(store.dataUrls);
            const needsSkills = rawVariants.some(v => populated(v.skill));
            const needsSkillNames = needsSkills || rawVariants.some(v =>
                Array.isArray(v.equipSkills) && v.equipSkills.some(slot => slot?.key));
            const needsBoards = rawVariants.some(v => Object.values(v.paragon ?? {}).some(b => b && !b.deleted));
            const needsAffix = rawVariants.some(v => Object.values(v.gear ?? {}).some(g => g?.mods?.length));
            const needsWarplan = rawVariants.some(v => populated(v.warplan));
            const needsExpertise = rawVariants.some(v => populated(v.expertise));
            const needed = [needsExpertise && "expertise", needsSkills && "skilltree", needsSkillNames && "skills",
                needsAffix && "affix", needsBoards && "paragon", needsWarplan && "warplan"].filter(Boolean);
            if (!clicked && needsSkills && (!cachedDirectory(store, catalogs, "skilltree") ||
                    !cachedDirectory(store, catalogs, "skills"))) {
                const tab = document.getElementById("variant-tab-skills");
                if (tab) {
                    tab.click();
                    clicked = true;
                    if (now < deadline) continue;
                }
            }
            directoryDeadline ??= Math.min(now + 3000, deadline);
            if (now >= directoryDeadline || needed.every(k => catalogs[k] || cachedDirectory(store, catalogs, k))) {
                return {store, build, rawVariants, catalogs, needsExpertise, needsSkills, needsBoards, needsAffix, needsWarplan};
            }
        }
    }
    try {
        const {store, build, rawVariants, catalogs, needsExpertise, needsSkills, needsBoards, needsAffix, needsWarplan} = await waitForPlanner();
        // One deadline also covers the optional legacy effect lookup.
        let signal;
        async function directory(kind) {
            const key = "zhCN_" + kind;
            const cached = cachedDirectory(store, catalogs, kind);
            if (cached) return cached;
            if (!catalogs[kind] && !store.dataUrls?.[key] && catalogs.skilltree) {
                const url = new URL(catalogs.skilltree);
                url.pathname = url.pathname.replace("skilltree_zhCN.json", kind + "_zhCN.json");
                catalogs[kind] = url.href;
            }
            if (!catalogs[kind]) return null;
            signal ??= AbortSignal.timeout(12000);
            const response = await fetch(catalogs[kind], {
                credentials:"omit", redirect:"error", signal
            });
            return response.ok ? response.json() : null;
        }
        // Optional projections share the planner's own URLs and one request
        // per catalog. In particular a seal on gear and a charm must not race
        // two independent downloads of the same talisman revision.
        const optional = new Map();
        function lookup(kind) {
            if (!catalogs[kind] && !cachedDirectory(store, catalogs, kind)) return null;
            if (!optional.has(kind)) optional.set(kind, directory(kind));
            return optional.get(kind);
        }
        const fields = (row, names) => Object.fromEntries(names
            .filter(k => Object.hasOwn(row, k)).map(k => [k, row[k]]));
        const validText = value => typeof value === "string" && value.trim().length > 0;
        function projectRows(rows, keys, project) {
            const index = new Map(), ids = new Map();
            for (const row of Array.isArray(rows) ? rows : []) {
                if (uint(row?.id) && row.id) ids.set(row.id,(ids.get(row.id) || 0) + 1);
                if (!validText(row?.key) || keys && !keys.has(row.key)) continue;
                index.set(row.key, index.has(row.key) ? null : row);
            }
            return [...index.values()].filter(row => row && ids.get(row.id) === 1)
                .map(project).filter(Boolean);
        }
        async function mercenaryDefinitions() {
            if (!rawVariants.some(v => populated(v.mercenary))) return;
            const raw = await lookup("mercenary");
            // The actual directory spells this table "mecenaries". Node IDs
            // restart for each member. Resolve skills by key AND owner only.
            if (![raw?.mecenaries,raw?.skills,raw?.skillTree,raw?.opportunity]
                .every(rows => Array.isArray(rows) && rows.length)) {
                issues.add("佣兵目录缺失或格式异常");
                return;
            }
            const byKey = new Map();
            for (const row of raw.skills) {
                if (!validText(row?.key)) continue;
                byKey.set(row.key, byKey.has(row.key) ? null : row);
            }
            const members = raw.mecenaries.map(member => {
                const nodes = raw.skillTree.filter(n => n?.mercenary === member.key).map(n => {
                    const skill = byKey.get(n.key);
                    if (!skill || skill.char !== member.key) throw Error("佣兵技能归属未确认");
                    return {
                        ...fields(n, ["id","key","section","group","active_rank","total_rank",
                            "no_interact","global_req","choice","pre_req","left","top"]),
                        skill:fields(skill,["id","key","char","name","icon","active","ranks"])
                    };
                });
                return {...fields(member,["key","name","typeName"]), nodes};
            });
            const opportunities = raw.opportunity.map(o => fields(o,["key","icon","desc"]));
            if (external) {
                // A cast of one specific player Power uses the skill's own label and icon.
                const {data} = external;
                const tree = data.skilltree?.[build.char]?.nodes || [];
                const referenced = new Set(rawVariants.map(v=>v.mercenary?.opportunity).filter(validText));
                for (const key of referenced) {
                    if (opportunities.some(o=>o.key===key)) continue;
                    const matches = (data.skills || []).filter(s=>s.char===build.char && s.active &&
                        data.group?.[s.id]===29 && data.sno?.[s.id]===key);
                    const s = matches[0];
                    if (matches.length!==1 || !validText(s.name) || !uint(s.icon) || !s.icon ||
                        tree.filter(n=>n.reward?.power===key && n.reward.id===s.id && n.reward.mod==null).length!==1 ||
                        opportunities.length>=64) {
                        issues.add("援兵触发技能未确认");
                        continue;
                    }
                    opportunities.push({key,icon:s.icon,desc:s.name});
                }
            }
            return {members, opportunities};
        }
        async function socketCatalog() {
            const items = rawVariants.flatMap(v => Object.values(v.gear ?? {}));
            const sockets = items.flatMap(item => {
                if (item?.sockets == null) return [];
                if (!Array.isArray(item.sockets)) {
                    issues.add("装备插孔格式异常");
                    return [];
                }
                return item.sockets;
            });
            if (!sockets.length) return;
            const [r, g] = await Promise.allSettled(["rune","gem"].map(kind =>
                sockets.some(s => s?.type === kind) ? lookup(kind) : null));
            // These small directories include non-targets. A different rank
            // or a conflicting rune on the same card is useful negative evidence.
            const runes = projectRows(r.value, null, row => {
                const action = row.type === "ConditionRune" ? "condition" :
                    row.type === "EffectRune" ? "effect" : null;
                if (!action || ![row.name,row.engName,row[action === "condition" ? "prefix" : "suffix"]].every(validText) ||
                    !uint(row.icon) || !row.icon || !uint(row.value) || !row.value ||
                    !Array.isArray(row.affixesDesc) || !row.affixesDesc.some(a => a?.type === action) ||
                    !row.affixesDesc.every(a => validText(a?.line) && validText(a.type))) return;
                return {...fields(row,["id","key","icon","name","engName","type","value","prefix","suffix",
                    "quality","rarity","variable"]),affixesDesc:row.affixesDesc.map(a => fields(a,["type","line"]))};
            });
            const gems = projectRows(g.value, null, row => {
                if (!validText(row.name) || !uint(row.icon) || !row.icon || !uint(row.requireLv) ||
                    !Array.isArray(row.affixesDesc) || !row.affixesDesc.every(validText) ||
                    !["武器","防具","首饰"].every(host =>
                        row.affixesDesc.filter(line => {
                            const i = line.search(/[:：]/);
                            return i >= 0 && line.slice(0,i).trim() === host && line.slice(i+1).trim();
                        }).length === 1)) return;
                return fields(row,["id","key","name","icon","requireLv","affixesDesc"]);
            });
            for (const item of items) {
                const slots = item?.sockets;
                if (!Array.isArray(slots) || !slots.length) continue;
                const pair = slots.some(s => s?.type === "rune");
                if (slots.length > 2 || pair && slots.length !== 2) issues.add("装备插孔组合不完整");
                for (const [i, s] of slots.entries()) {
                    if (s?.type === "rune") {
                        const role = i === 0 ? "ConditionRune" : "EffectRune";
                        if (!runes.some(t => t.type === role && t.key === s.key && t.icon === s.icon))
                            issues.add("符文目录、图标或孔位未确认");
                    } else if (s?.type === "gem") {
                        if (pair || !gems.some(t => t.key === s.key && t.icon === s.icon))
                            issues.add("宝石目录、图标或孔位未确认");
                    } else issues.add("装备插孔类型未确认");
                }
            }
            return runes.length || gems.length ? {runes,gems} : undefined;
        }
        async function charmDefinitions() {
            const entries = rawVariants.flatMap(v => {
                if (v.charms != null && !Array.isArray(v.charms)) issues.add("护身符格式异常");
                return Array.isArray(v.charms) ? v.charms.filter(populated) : [];
            });
            if (!entries.length) return;
            const t = await lookup("talisman");
            const sets = new Set();
            function slice(kind, type) {
                const targets = entries.filter(item => item.type === type);
                // An ambiguous base can still have independently verified rolls.
                // Keep those rolls in the catalog without requesting an invented item.
                const identified=targets.filter(item=>!(external && !item.key &&
                    (type==="HoradricSeal" || (type==="Charm" && validText(item.name)))));
                const keys = new Set(identified.map(item => item.key));
                const source = t?.[kind];
                const items = projectRows(source, keys, row => {
                    if (row.type !== type || !validText(row.name) || !uint(row.icon) || !row.icon) return;
                    if (validText(row.set)) sets.add(row.set);
                    const same = source.filter(s => s?.type === type && s.icon === row.icon);
                    return {...fields(row,["id","key","name","engName","icon","type","quality","char",
                        "levelRequirement","set","slots","qualityLevel","affixesDesc"]),
                        sharedIcon:same.length > 1,
                        sharedIdentity:same.some(s => s.key !== row.key && s.name === row.name)};
                });
                const names = new Set(targets.flatMap(item => Array.isArray(item.mods) ?
                    item.mods.map(m => m?.name) : []));
                const affixes = projectRows(t?.affixes?.[kind], names, row =>
                    fields(row,["id","key","itemType","charType","desc","descTpl","effectList","attributes"]));
                if (items.length !== keys.size || affixes.length !== names.size ||
                    identified.some(item => !items.some(row => row.key === item.key && row.icon === item.icon)))
                    issues.add("神符或封印目录缺失或键未解析");
                return {items, affixes};
            }
            const charm = slice("charm","Charm"), seal = slice("seal","HoradricSeal");
            if (entries.some(item => !["Charm","HoradricSeal"].includes(item.type))) issues.add("护身符类型未确认");
            const keys = new Set(entries.map(item => item.horadric?.key).filter(validText));
            const horadric = projectRows(t?.horadric?.affixes,keys,row => fields(row,
                ["id","key","kind","descTpl","slots","classes","itemLabels","qualityMask","setKey","condition"]));
            for (const row of horadric) if (validText(row.setKey)) sets.add(row.setKey);
            const itemSets = Object.fromEntries([...sets].flatMap(key => {
                const row = t?.itemSets?.[key];
                if (!uint(row?.id) || !validText(row.name) || !Array.isArray(row.bonuses)) return [];
                return [[key,{id:row.id,name:row.name,bonuses:row.bonuses.map(b =>
                    fields(b,["required","affix","affixesDesc"]))}]];
            }));
            if (keys.size !== horadric.length || sets.size !== Object.keys(itemSets).length)
                issues.add("护身符附加或套装未解析");
            return {seal:seal.items,charm:charm.items,affixes:{seal:seal.affixes,charm:charm.affixes},itemSets,horadric};
        }
        async function equipmentEffects() {
            const aspects = new Set(), uniques = new Set(), untyped = new Set(), extra = new Set();
            // Numeric slot placeholders carry no effect identity. Never
            // manufacture a key from a translated title or the equipped class.
            const add = (keys, k) => {
                if (typeof k === "string" && k && !/^\d+$/.test(k)) keys.add(k);
            };
            for (const v of rawVariants) for (const g of Object.values(v.gear ?? {})) {
                if (g?.type === "legendary") add(aspects, g.key);
                if (g?.type === "uniqueItem") add(uniques, g.key);
                if (g?.type == null) add(untyped, g?.key);
                add(aspects, g?.transfiguredAspect);
                add(extra, g?.horadric?.key);
            }
            // Optional catalogs use only cached rows or URLs actually supplied
            // by this planner. No derived skill-tree URLs on older pages.
            const available = kind => catalogs[kind] || cachedDirectory(store, catalogs, kind);
            const request = (keys, kind) => keys.size ? lookup(kind) : null;
            // Older variants may provide just the key. Keep exact matches
            // in their original namespaces without guessing a type.
            const aspectKeys = new Set([...aspects, ...untyped]);
            const uniqueKeys = new Set([...uniques, ...untyped]);
            const [a, u, t] = await Promise.allSettled([
                request(aspectKeys, "aspect"), request(uniqueKeys, "uniqueItem"), request(extra, "talisman")
            ]);
            const fields = ["key","id","name","source","char","type","quality","group","classes",
                "level","levels","requiredLevel","levelRequirement","ranks","ranges","values",
                "condition","conditions","attributes","slots","affixesDesc","desc","descTpl"];
            const select = (row, names) => Object.fromEntries([...fields, ...names]
                .filter(k => Object.hasOwn(row, k)).map(k => [k, row[k]]));
            const pick = (keys, rows, names) => {
                const found = new Map();
                for (const row of Array.isArray(rows) ? rows : []) {
                    if (!keys.has(row?.key)) continue;
                    // A duplicate identity cannot be resolved by array order.
                    found.set(row.key, found.has(row.key) || !uint(row.id) ? null : select(row, names));
                }
                return Object.fromEntries([...found].filter(([,row]) => row));
            };
            const aspect = pick(aspectKeys, a.value, ["aspectType","aspectTypeName","relatedSkillId"]);
            const uniqueItem = pick(uniqueKeys, u.value, ["oldKey","isMythic","isRuneword","runewordRecipe",
                "equipType","equipTypeName","armor","damage","damageDetails","implict","implicits",
                "explicits","classAffixes","affixChoices"]);
            const horadric = pick(extra, t.value?.horadric?.affixes,
                ["kind","itemLabels","qualityMask","setKey"]);
            const missing = new Set([...extra].filter(key => !Object.hasOwn(horadric, key)));
            const legacy = request(missing, "horadricPower");
            const horadricPower = pick(missing, await legacy?.catch(() => null),
                ["itemType","socketable","extra"]);
            const sets = new Set();
            for (const row of Object.values(horadric)) {
                add(sets, row.setKey);
                add(sets, row.condition?.setKey);
            }
            const itemSets = Object.fromEntries([...sets].flatMap(key => {
                const row = t.value?.itemSets?.[key];
                return uint(row?.id) && Array.isArray(row.bonuses) ? [[key, select(row, ["bonuses"])]] : [];
            }));
            const size = map => Object.keys(map).length;
            const unresolved = (keys, map) => [...keys].some(key => !Object.hasOwn(map, key));
            if ((unresolved(aspects, aspect) && available("aspect")) ||
                (unresolved(uniques, uniqueItem) && available("uniqueItem")) ||
                (size(horadricPower) < missing.size && (available("talisman") || available("horadricPower"))) ||
                size(itemSets) < sets.size) issues.add("装备效果目录缺失或键未解析");
            const effects = {aspect, uniqueItem, horadric, itemSets, horadricPower};
            return Object.values(effects).some(size) ? effects : undefined;
        }
        if (progress) window.ipc.postMessage("guide:catalogs");
        const results = await Promise.allSettled([
            directory("skilltree"), directory("skills"),
            needsAffix ? directory("affix") : null, needsBoards ? directory("paragon") : null,
            needsWarplan ? directory("warplan") : null,
            needsExpertise ? directory("expertise") : null,
            equipmentEffects().catch(() => { issues.add("装备效果目录不可用"); }),
            socketCatalog().catch(() => { issues.add("装备插孔目录不可用"); }),
            charmDefinitions().catch(() => { issues.add("护身符目录不可用"); }),
            mercenaryDefinitions().catch(() => { issues.add("佣兵目录不可用"); })
        ]);
        if (progress) window.ipc.postMessage("guide:plans");
        const [trees, skills, affix, paragon, warplan, expertise, gearEffects, gearSockets, charmCatalog, mercenaryCatalog] = results.map(r => r.value);

        // Project only definitions, never a second copy of a variant's choices.
        // A foreign class or duplicate key cannot supply a name or an assignment.
        function classDefinitions() {
            const choices = new Set(), bindings = new Set(), learned = new Set(), arsenal = new Set();
            for (const v of rawVariants) {
                for (const [reward, points] of Object.entries(v.skill || {})) {
                    if (uint(points) && points > 0) learned.add(reward.split("_", 1)[0]);
                }
            }
            for (const row of Array.isArray(skills) ? skills : []) {
                if (row?.char === build.char && learned.has(String(row.id)) &&
                    typeof row.key === "string" && row.key) bindings.add(row.key);
            }
            for (const v of rawVariants) {
                if (v.expertise != null && !Array.isArray(v.expertise)) issues.add("职业机制格式异常");
                if (Array.isArray(v.expertise)) for (const key of v.expertise.flat()) {
                    if (typeof key === "string" && key.length) choices.add(key);
                    else issues.add("职业机制键异常");
                }
                if (Array.isArray(v.equipSkills)) for (const slot of v.equipSkills) {
                    if (typeof slot?.key === "string" && slot.key) {
                        bindings.add(slot.key);
                        if (slot.arsenal != null || slot.arsenalOptions != null) arsenal.add(slot.key);
                    } else if (slot?.arsenal != null) issues.add("职业机制的技能键异常");
                }
            }
            if (build.char === "Sorcerer") for (const key of choices) bindings.add(key);
            if (!choices.size && !bindings.size) return;
            const fields = (row, keys) => Object.fromEntries(keys.filter(k => Object.hasOwn(row,k))
                .map(k => [k,row[k]]));
            // A positive rank and its optional modifier need the reward's own
            // node ID. A duplicated reward can never validate another branch.
            const rewards = new Map();
            const tree = trees?.[build.char]?.nodes;
            for (const n of Array.isArray(tree) ? tree : []) {
                const r = n?.reward;
                if (!uint(n?.id) || !r?.id || !hasPosition(n)) continue;
                const key = r.mod == null ? String(r.id) : r.id + "_" + r.mod;
                rewards.set(key, rewards.has(key) ? undefined : n.id);
            }
            const select = (keys, data, project, label) => {
                const rows = new Map();
                for (const row of Array.isArray(data) ? data : []) {
                    if (row?.char !== build.char || !keys.has(row.key)) continue;
                    rows.set(row.key, rows.has(row.key) || typeof row.name !== "string" || !row.name.trim()
                        ? null : project(row));
                }
                const found = [...rows.values()].filter(Boolean);
                if (found.length !== keys.size) issues.add(label + "目录缺失或键未解析");
                return found;
            };
            return {char:build.char,
                expertise:select(choices, expertise, e => fields(e,
                    ["char","key","name","category","group","ranks","keywordSkillId","keywordMode"]), "职业机制"),
                skills:select(bindings, skills, s => ({...fields(s, ["char","key","id","name","icon"]),
                    // Keep the skill directory independent from the author's choices.
                    // Explicit null distinguishes a missing definition from a pre-check v1 cache.
                    ...(s.char === "Barbarian" && (arsenal.has(s.key) || s.arsenalOptions != null) ? {
                        arsenalOptions:s.arsenalOptions ?? null, requirements:s.requirements ?? null
                    } : {}),
                    node:rewards.get(String(s.id)),
                    mods:(Array.isArray(s.mods) ? s.mods : []).filter(m=>typeof m?.engName === "string")
                        .map(m=>({...fields(m, ["id","name","engName","icon"]),
                            node:rewards.get(s.id + "_" + m.id)}))}), "技能")};
        }
        const classCatalog = classDefinitions();
        const branches = new Map();
        for (const raw of Array.isArray(warplan) ? warplan : []) {
            const branch = branches.has(raw?.key) ? null : warplanBranch(raw);
            if (!branch) issues.add("战争计划目录缺失或布局异常");
            branches.set(raw?.key, branch);
        }
        const warplanCatalog = [...branches.values()].filter(Boolean);
        if (needsWarplan && !warplanCatalog.length) issues.add("战争计划目录缺失或布局异常");
        function checkWarplan(plan, warn) {
            if (plan == null) return;
            if (Array.isArray(plan) || typeof plan !== "object") return warn("战争计划格式异常");
            if (!warplanCatalog.length) return;
            for (const [key,picks] of Object.entries(plan)) {
                const branch = branches.get(key);
                if (!branch) { warn("战争计划分支未解析 · " + key); continue; }
                if (!picks || Array.isArray(picks) || typeof picks !== "object") {
                    warn("战争计划点数异常 · " + key);
                    continue;
                }
                let total = 0;
                for (const [id,value] of Object.entries(picks)) {
                    const node = branch.nodes.find(n => String(n.id) === id);
                    if (!node || !["passive","choice"].includes(node.type) || !uint(value) || value > node.ranks) {
                        warn("战争计划节点或点数未解析 · " + key + "/" + id);
                    } else total += value;
                }
                if (total > branch.maxPoints) warn("战争计划点数超限 · " + key);
            }
        }
        const tree = trees?.[build.char]?.nodes;
        const icons = catalog.icons?.[build.char];
        let hubs = Array.isArray(tree) ? tree.filter(n => n?.root === 1 && !n.reward)
            .sort((a,b) => (a.requiredLevel ?? 0)-(b.requiredLevel ?? 0)) : [];
        if (!Array.isArray(icons) || icons.length !== 6 || !icons.every(uint) ||
            hubs.length !== 6 || !hubs.every(hasPosition)) {
            hubs = [];
            if (needsSkills || !icons) issues.add("技能树目录或职业定位模板不可用");
        }
        const xy = pos => ({x:Math.round((pos.x*0.1299629623+1277.46)*10)/10,y:Math.round((pos.y*0.2437424455+2558.42)*10)/10});
        const meta = new Map((Array.isArray(skills) ? skills : []).filter(s => s?.char === build.char).map(s => [s.id,s]));
        if (needsSkills && !meta.size) issues.add("技能名称目录不可用");
        const nodes = new Map();
        for (const n of Array.isArray(tree) ? tree : []) {
            const r=n?.reward;
            if (!r?.id || !uint(n.id) || !hasPosition(n)) continue;
            const k=r.mod == null ? String(r.id) : r.id+"_"+r.mod;
            if (nodes.has(k)) {
                nodes.set(k, null);
                continue;
            }
            nodes.set(k, {id:n.id, name:String(meta.get(r.id)?.name || r.power || k), kind:r.mod == null?"skill":r.mod>=2686060809?"major":"minor", maxRanks:uint(r.ranks) ? r.ranks : 1, ...xy(n.pos)});
        }
        const classData=paragon?.[build.char];
        const definitions=Object.create(null), boards=new Map();
        const nodeTypes={...paragon?.Generic?.node,...classData?.node};
        function cellType(key) {
            if (!key) return 0;
            if (key==="Generic_Socket") return 5;
            if (key==="Generic_Gate") return 6;
            if (key.startsWith("StartNode")) return 7;
            const rarity=nodeTypes[key]?.rarity;
            return [2,3,4].includes(rarity) ? rarity : 1;
        }
        const boardEntries = Object.entries(classData?.board ?? {});
        for (const [id,def] of boardEntries) {
            if (!Array.isArray(def?.data) || def.data.length !== 21 || typeof def.name !== "string" ||
                !def.data.every(row => typeof row === "string")) continue;
            const grid=def.data.map(row=>row.split(","));
            if (grid.some(row=>row.length!==21)) continue;
            boards.set(id,grid);
            definitions[id]={name:def.name,cells:grid.flat().map(cellType)};
        }
        const paragonCatalogComplete = boards.size > 0 && boards.size === boardEntries.length;
        if (needsBoards && !paragonCatalogComplete) issues.add("巅峰盘目录缺失或布局异常");
        function route(raw, warn) {
            let complete=true,partial=false;
            const placed=[];
            for (const [id,b] of Object.entries(raw ?? {}).filter(([,b])=>b && !b.deleted && Object.keys(b).length)
                    .sort((a,b)=>(a[1].index ?? 0)-(b[1].index ?? 0))) {
                const grid=boards.get(id);
                if (!grid || !Array.isArray(b.data) || !Number.isInteger(b.rotate ?? 0)) {
                    complete=false;
                    continue;
                }
                const rotation=((b.rotate ?? 0)%4+4)%4;
                function cell(key) {
                    const m=/^(\d{1,2})_(\d{1,2})_(.+)$/.exec(key);
                    if (m && grid[+m[1]]?.[+m[2]]===m[3]) return [+m[1],+m[2]];
                    complete=false;
                }
                const selected=[...new Set(b.data ?? [])].map(cell).filter(Boolean);
                const gates=new Set();
                for (let [r,c] of selected) {
                    if (grid[r][c]!=="Generic_Gate") continue;
                    for(let i=0;i<rotation;i++) [r,c]=[c,20-r];
                    gates.add(r+","+c);
                }
                const glyphs=[];
                for (const [key,glyph] of Object.entries(b.glyph ?? {})) {
                    const socket=cell(key);
                    const name = classData.glyph?.[glyph]?.name;
                    const rank = b.glyphRank?.[key];
                    if (typeof name !== "string") warn("雕文键未解析");
                    if (rank != null && !uint(rank)) warn("雕文等级无效");
                    if (socket && typeof glyph === "string") {
                        glyphs.push({cell:socket,name:typeof name === "string" ? name : glyph,rank:uint(rank) ? rank : null});
                    }
                }
                const x=b.x ?? 0, y=b.y ?? 0;
                let connection=null,connections;
                if(placed.length || b.parent) {
                    const candidates=[];
                    for(const p of placed) {
                        const dx=x-p.x,dy=y-p.y;
                        if(Math.abs(dx)+Math.abs(dy)!==1) continue;
                        if(p.gates.has([10+dy*10,10+dx*10].join(",")) && gates.has([10-dy*10,10-dx*10].join(",")))
                            candidates.push({parent:p.board.id,direction:[dx,dy]});
                    }
                    // Some builds retain a stale parent after replacing a board.
                    // Infer a connection only for one unique pair of selected gates.
                    // The original parent remains available on source.paragon.
                    if(external && Array.isArray(b.connections) && candidates.length>1 &&
                        candidates.length===b.connections.length && candidates.every(({parent,direction})=>
                            b.connections.some(link=>link?.parent===parent &&
                                direction.every((v,i)=>link.direction?.[i]===v)))) {
                        connections=candidates;
                    } else {
                        connection=candidates.find(c=>c.parent===b.parent) ?? (candidates.length===1 ? candidates[0] : null);
                        if(!connection) {
                            if(external && b.freePlacement===true && !candidates.length) partial=true;
                            else complete=false;
                        }
                    }
                }
                placed.push({x,y,gates,board:{id,rotation,selected,glyphs,connection,...(connections?{connections}:{})}});
            }
            if (!complete && paragonCatalogComplete) warn("巅峰盘节点或连接未确认");
            if(external && placed.length && !definitions[placed[0].board.id].cells.includes(7)) partial=true;
            return {paragon:placed.map(p=>p.board),paragonTopologyComplete:complete && placed.length>0 && !partial,
                ...(partial && complete?{paragonPartial:true}:{})};
        }
        const affixes = Array.isArray(affix) ? affix : Array.isArray(affix?.affix) ? affix.affix : [];
        const entries=new Map(affixes.filter(e=>typeof e?.key === "string").map(e=>[e.key,e]));
        if (needsAffix && !entries.size) issues.add("装备词缀目录不可用");
        const affixLabel = entry => (typeof entry?.descTpl === "string" ? entry.descTpl : "").replace(/\{\/?(?:c(?:_\w+)?|u|b|i)\}/g,"").replace(/\[[^\]\n]*\{VALUE\d*\}[^\]\n]*\]|\{VALUE\d*\}/gi,"").replace(/^[ +%x×\t-]+|[ +%x×\t-]+$/g,"");
        const affixVocabulary = [...new Set(affixes.map(affixLabel).filter(Boolean))];
        // Only observed weapon slots can fall back to an item type. A new slot
        // containing a familiar weapon is still an unknown assignment.
        const weaponSlots = new Set(["5", "6", "12", "13"]);
        // Keep the per-key meaning once. Two different modifiers can have
        // the same displayed label but different units or recipes.
        const gearMods = Object.create(null);
        const targets = (gear, warn) => Object.entries(gear || {}).flatMap(([slot,item])=>{
            const weapon=weaponSlots.has(slot) && catalog.types?.[item?.itemType];
            const part=catalog.slots?.[slot] || weapon;
            const untypedWeapon=external && weaponSlots.has(slot) && !part;
            if ((!untypedWeapon && typeof part !== "string") || typeof item?.name !== "string") {
                warn("未识别装备部位或名称 · " + slot);
                return [];
            }
            if (item.mods != null && !Array.isArray(item.mods)) {
                warn("装备词缀格式异常 · " + slot);
                return [];
            }
            const labels = new Set();
            let unresolved = 0;
            for(const m of item.mods||[]){
                if(typeof m?.name==="string")continue;
                if(external && m?.tempered && Array.isArray(m.candidates)){
                    const effect=external.data.temperEffects?.find(e=>e.candidates.length===m.candidates.length &&
                        e.candidates.every(k=>m.candidates.includes(k)));
                    const template=effect && entries.get(effect.template)?.descTpl;
                    const label=template && affixLabel({descTpl:template.replace(/\[\{VALUE\d*\}\]/gi,"—")});
                    if(label){
                        m.label=label;
                        m.labelKey=effect.template;
                        continue;
                    }
                }
                const rows=external&&uint(m?.family)&&Array.isArray(m.candidates)
                    ? [...new Set(m.candidates)].map(k=>entries.get(k)) : [];
                if(rows.length>1 && affixLabel(rows[0]) && rows.every(r=>r?.family===m.family&&r.descTpl===rows[0].descTpl)){
                    // A verified family describes the displayed attribute only. Never select an arbitrary SNO.
                    m.label=affixLabel(rows[0]);
                    warn("武器词缀仅确认到词缀族 · "+slot);
                }else unresolved++;
            }
            for (const key of new Set((item.mods || []).map(m=>m?.name).filter(k=>typeof k==="string"))) {
                const entry=entries.get(key);
                const label=affixLabel(entry);
                if (!label) { unresolved++; continue; }
                labels.add(entry.tempered ? label + "（回火）" : label);
                if (typeof entry.tempered === "boolean") {
                    const eligibility = list => Array.isArray(list) && list.every(x=>typeof x==="string") ? list : undefined;
                    gearMods[key] = {label, tempered:entry.tempered, descTpl:entry.descTpl};
                    if (uint(entry.id) && entry.id > 0) gearMods[key].snoAffix = entry.id;
                    if (Array.isArray(entry.effectList)) {
                        gearMods[key].ranges = entry.effectList.filter(x=>x &&
                            [x.ipower,x.min,x.max].every(Number.isFinite)).map(x=>[x.ipower,x.min,x.max]);
                    }
                    if (entry.tempered && typeof entry.groupName==="string" && entry.groupName.trim()) {
                        Object.assign(gearMods[key], {groupName:entry.groupName,
                            itemType:eligibility(entry.itemType), charType:eligibility(entry.charType)});
                    }
                }
            }
            if (unresolved && entries.size) warn("装备词缀键未解析 · " + slot);
            // Keep the exact modifier descriptions for the desktop, never target an unknown weapon in OCR.
            if (untypedWeapon) {
                if(item.itemType!==null) warn("武器子类型待确认 · " + slot);
                return [];
            }
            return weapon || labels.size || unresolved || item.name.endsWith("威能") ? [{slot:part,name:item.name,labels:[...labels],unresolved}] : [];
        });
        // A D2Core bar can have stale rank/mod fields after changing a tree.
        // Only recover the displayed modifier when both learned nodes and
        // the skill's unique alternate icon agree within this variant.
        function resolveBarModifier(slot, skill) {
            if (!slot?.key || !uint(slot.icon) || !slot.icon || !Array.isArray(slot.mods) || slot.mods.length) return slot;
            const row = classCatalog?.skills.find(s => s.key === slot.key);
            if (!row || !uint(row.icon) || row.icon === slot.icon) return slot;
            const learned = key => {
                const points = skill[key], node = nodes.get(key);
                return node && uint(points) && points > 0 && points <= node.maxRanks;
            };
            if (!learned(String(row.id))) return slot;
            const matches = row.mods.filter(m => m.icon === slot.icon);
            if (matches.length !== 1) return slot;
            const mod = matches[0];
            if (!mod.engName || !uint(mod.id) || !learned(row.id + "_" + mod.id)) return slot;
            return {...slot, mods:[mod.engName]};
        }
        const variants=rawVariants.map((v,i)=>{
            const source = variantSource(v, i+1);
            if (!external && source.skill && Array.isArray(source.equipSkills))
                source.equipSkills = source.equipSkills.map(slot=>resolveBarModifier(slot, source.skill));
            const warn = reason => issues.add("方案 " + source.number + " · " + reason);
            checkWarplan(source.warplan, warn);
            const selected=[];
            let unmatched=0, totalPoints=0;
            for(const [key,points] of Object.entries(v.skill || {})){
                if (points === 0) continue;
                if (!uint(points) || !uint(totalPoints + points) || !nodes.get(key)) {
                    unmatched++;
                    continue;
                }
                totalPoints += points;
                selected.push({...nodes.get(key),points});
            }
            if (unmatched && hubs.length) warn("技能节点未匹配");
            return {name:source.name || "方案 "+source.number,source,nodes:selected,totalPoints,unmatched,
                gearAffixes:targets(v.gear, warn),...route(v.paragon, warn)};
        });
        const source = {
            version:1, revision:await revisionOf(build, rawVariants),
            season:uint(build.season) ? build.season : null,
            channel:typeof build.d4DataChannel === "string" ? build.d4DataChannel : null,
            catalogs, issues:[...issues]
        };
        if (external) {
            source.platform = external.platform;
            source.url = external.url;
            source.channel = external.platform;
            source.clientBuild = external.data.build;
            if (build.related?.length) source.related = build.related;
        }
        post({build:{bd:expected,title:String(build.title || expected),class:build.char,source,variants,affixVocabulary,
          classCatalog,gearSockets,charmCatalog,mercenaryCatalog,
          gearMods:Object.keys(gearMods).length ? gearMods : undefined,
          gearEffects, warplanCatalog:warplanCatalog.length ? warplanCatalog : undefined,
          paragonBoards:definitions,paragonCatalogComplete,hubs:hubs.map((h,i)=>({...xy(h.pos),icon:icons[i],
          distinctive:Object.entries(catalog.icons).every(([k,v])=>k===build.char || v[i]!==icons[i]),unique_icon:Object.values(catalog.icons).flat().filter(id=>id===icons[i]).length===1}))}});
    } catch(error) {post({error:String(error.message || error)});}
})
