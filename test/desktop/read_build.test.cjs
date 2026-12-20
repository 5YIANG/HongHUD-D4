const { test } = require("node:test");
const assert = require("node:assert/strict");
const { importBuild, replay } = require("./import_fixture.cjs");

test("25At variant 4 binds Sky and Soil only with both spent rewards and a unique matching bar icon", async () => {
    const {gunzipSync} = require("node:zlib");
    const {readFileSync} = require("node:fs");
    const data = JSON.parse(gunzipSync(readFileSync(require.resolve("../../data/import-catalog.json.gz"))));
    const slot = {key:"spiritborn_the_devourer", icon:2647914824, mods:[], rank:0};
    const skill = {1663210:1, "1663210_140266582":1, "1663210_140266584":1, "1663210_2686060811":1};
    const variants = [
        {skill, equipSkills:[slot]},
        {skill:{...skill, "1663210_2686060811":0}, equipSkills:[slot]},
        {skill:{...skill, 1663210:0}, equipSkills:[slot]},
        {skill, equipSkills:[{...slot,icon:123}]},
        {skill, equipSkills:[{...slot,mods:["Instant Kill"]}]}
    ];
    const store = {data:{d4_build_25At:{data:{is_public:true,char:"Spiritborn",variants}},
        zhCN_skilltree:data.skilltree, zhCN_skills:data.skills}};
    const project = async () => (await importBuild(store,"25At")).build.variants.map(v=>v.source.equipSkills[0].mods);
    assert.deepEqual(await project(),[["Sky and Soil"],[],[],[],["Instant Kill"]]);
    assert.deepEqual(slot.mods,[]);
    const row = data.skills.find(s=>s.key===slot.key);
    row.mods.find(m=>m.engName==="Instant Kill").icon=slot.icon;
    assert.deepEqual((await project())[0],[]);
});

test("25BM variant 5 imports the leveling helm with both armor targets", async () => {
    const keys = ["S04_CoreStat_Strength", "S04_Armor", "S04_Life",
        "S04_Resistance_All", "Tempered_Generic_Armor_Tier3"];
    const templates = ["[{VALUE}|~|] 点力量", "+[{VALUE}] 护甲值", "+[{VALUE}] 生命上限",
        "+[{VALUE}] 点全元素抗性", "+[{VALUE}] 护甲值"];
    const values = [121, 1225, 1450, 400, 2000];
    const variants = ["《巨人旋风》", "《溶解旋风》", "《双重横扫》", "《狂乱》",
        "开荒《旋风斩》", "中期《旋风斩》"].map(name => ({name}));
    variants[4].gear = {0: {name: "主宰的威能", itemType: "Helm",
        mods: keys.map((name, i) => ({name, value: values[i]}))}};
    const nodes = Array.from({length: 6}, (_, i) => ({root: 1, pos: {x: i, y: 0}}));
    const store = {data: {
        d4_build_25BM: {data: {is_public:true, char: "Barbarian", variants}},
        zhCN_skilltree: {Barbarian: {nodes}}, zhCN_skills: [],
        zhCN_affix: {affix: keys.map((key, i) => ({key, descTpl: templates[i], tempered: i === 4,
            effectList:i===0?[{ipower:900,min:100,max:121,other:'ignored'},null,{ipower:0}]:undefined}))}
    }};
    const result = await importBuild(store, "25BM", require("../../src/shared/catalog.json"));
    assert.equal(result.error, undefined);
    assert.equal(result.build.gearMods.S04_Armor.tempered, false);
    assert.deepEqual(result.build.gearMods.S04_CoreStat_Strength.ranges,[[900,100,121]]);
    assert.equal(result.build.gearMods.Tempered_Generic_Armor_Tier3.tempered, true);
    assert.equal(result.build.gearMods.Tempered_Generic_Armor_Tier3.groupName, undefined);
    assert.deepEqual(result.build.variants[4].gearAffixes, [{
        slot: "头盔", name: "主宰的威能", unresolved: 0,
        labels: ["点力量", "护甲值", "生命上限", "点全元素抗性", "护甲值（回火）"]
    }]);
});

test("imports the level-zero hub first and joins rotated paragon gates", async () => {
    const name = "Barbarian";
    const tree = [19, 13, 8, 4, 3, undefined].map((requiredLevel, index) => ({
        root: 1, requiredLevel, pos: { x: index * 100, y: 0 }
    }));
    function board(gateRow, gateCol) {
        const cells = Array.from({ length: 21 }, () => Array(21).fill(""));
        cells[gateRow][gateCol] = "Generic_Gate";
        cells[10][10] = "Generic_Socket";
        return { name: "盘", data: cells.map(row => row.join(",")) };
    }
    const paragon = {
        start: { index: 0, data: ["0_10_Generic_Gate", "10_10_Generic_Socket"],
            glyph: { "10_10_Generic_Socket": "one" }, glyphRank: { "10_10_Generic_Socket": 150 } },
        next: { index: 1, y: -1, rotate: 1, data: ["10_20_Generic_Gate"] }
    };
    const store = { data: {
        d4_build_test: { data: { is_public:true, char: name, variants: [{ paragon }, { paragon: {
            ...paragon, next: { ...paragon.next, rotate: 0 }
        } }] } },
        zhCN_skilltree: { [name]: { nodes: tree } }, zhCN_skills: [], zhCN_affix: { affix: [] },
        zhCN_paragon: { [name]: { board: { start: board(0, 10), next: board(10, 20) },
            glyph: { one: { name: "利用" } } } }
    } };
    const result = await importBuild(store, "test", { icons: { [name]: [1,2,3,4,5,6] } });
    assert.equal(result.error, undefined);
    const { hubs, variants, paragonBoards, paragonCatalogComplete } = result.build;
    assert.equal(hubs[0].x, 1342.4);
    assert.equal(hubs[5].x, 1277.5);
    assert.equal(paragonCatalogComplete, true);
    assert.equal(paragonBoards.next.cells[10 * 21 + 20], 6);
    assert.equal(variants[0].paragonTopologyComplete, true);
    assert.deepEqual(variants[0].paragon[1].connection, { parent: "start", direction: [0,-1] });
    assert.deepEqual(variants[0].paragon[0].glyphs, [{ cell: [10,10], name: "利用", rank: 150 }]);
    assert.equal(variants[1].paragonTopologyComplete, false);
});

const catalogURL = kind => "https://cloudstorage.d2core.com/data/d4/74415/" + kind + "_zhCN.json?env=prod&v=2026120301";

function planner(variant) {
    const nodes = Array.from({length: 6}, (_, i) => ({root:1, pos:{x:i, y:0}}));
    nodes.push({id:10, pos:{x:1, y:2}, reward:{id:123, power:"BarbSkill", ranks:15}});
    const rows = Array.from({length:21}, () => Array(21).fill(""));
    rows[0][0] = "Generic_Socket";
    const board = {name:"盘", data:rows.map(row=>row.join(","))};
    return {
        dataUrls: {zhCN_skilltree:catalogURL("skilltree"), [catalogURL("paragon")]:catalogURL("paragon")},
        data: {
            d4_build_test: {data:{char:"Barbarian", is_public:true, season:16, d4DataChannel:"ptr",
                _updateTime:1797043679434, owner_nick:"private", variants:[variant]}},
            zhCN_skilltree: {Barbarian:{nodes}},
            zhCN_skills: [{id:123, char:"Barbarian", name:"旋风斩"}],
            zhCN_affix: [{key:"A", descTpl:"[{VALUE}] 护甲值"}, {key:"B", descTpl:"[{VALUE}] 护甲值"}],
            [catalogURL("paragon")]: {Barbarian:{board:{start:board}, glyph:{one:{name:"雕文"}}}}
        }
    };
}

function branch(key, name, label, ranks = 1) {
    return {key, name, rulesVersion:2, maxPoints:7, icon:17, rootIcon:18, nodes:[
        {id:550, type:"passive", name:label, ranks, pos:{x:-800,y:-720}, requiredLevel:2,
            icon:200, powerId:2664793, desc:"private"},
        {id:565, type:"root", pos:{x:0,y:-1200}},
        {id:764, type:"joint", pos:{x:-400,y:-960}, noCost:true},
    ], connections:[{node1:1,node2:2,corners:[]}, {node1:2,node2:0,corners:[]}]};
}

const warplanTrees = () => [
    branch("Warplans_Helltide", "地狱狂潮", "地狱奖赏"),
    branch("Warplans_BossLair", "巢穴首领", "炼狱欺诈"),
];

test("v1 preserves author choices, duplicates, grouping and unknowns without prose or personal metadata", async () => {
    const chosen = {
        gear: {8:{name:"太阳鸟颈饰", key:"Amulet_Unique_Spiritborn_100", core:false,
            mods:[{name:"A", value:0}, {name:"B", value:2, greater:true, critLevel:1}, {name:"A", value:3}],
            sockets:[{key:"trigger", type:"rune"}, {key:"effect", type:"rune"}],
            conditions:[{range:[1,3], required:false, options:["x","y"], count:2, priority:1}]}},
        charms: [{}, {key:"Talisman_Charm_Unique_Amulet_Unique_Spiritborn_100", type:"Charm"}],
        skill: {123:1, 456:0}, skillOrder:[{id:123, rank:1}, {id:123, rank:1, remove:true}],
        expertise:[["one","two"],["third"]], equipSkills:[{arsenal:null, arsenalOptions:["auto","dual"]}],
        warplan:{Warplans_Helltide:{550:1}, Warplans_BossLair:{550:1}}, seasonPower:{}, seasonpower:[{key:"old"}]
    };
    const store = planner({...chosen, desc:"private", guideSections:[{content:"private"}], video:"private",
        filters:[{title:"甲", config:"opaque", description:"private"}]});
    store.data.d4_build_test.data.variants.push({name:"方案 1", skillOrder:null});
    store.data.zhCN_warplan = warplanTrees();
    const {build} = await importBuild(store, "test");
    assert.equal(build.class, "Barbarian");
    assert.deepEqual(build.source, {version:1, revision:"1797043679434", season:16, channel:"ptr",
        catalogs:{skilltree:catalogURL("skilltree"), paragon:catalogURL("paragon"), expertise:catalogURL("expertise")},
        issues:["神符或封印目录缺失或键未解析","符文目录、图标或孔位未确认","职业机制目录缺失或键未解析"]});
    const [first, second] = build.variants;
    assert.deepEqual(first.source, {number:1, name:null, ...chosen, filters:[{title:"甲", config:"opaque"}]});
    assert.deepEqual(first.gearAffixes[0].labels, ["护甲值"]);
    assert.equal(first.name, second.name);
    assert.deepEqual(second.source, {number:2, name:"方案 1", skillOrder:null});
    assert.doesNotMatch(JSON.stringify(build), /private/);
});

const inserts = {
    runes: [
        {id:1,key:"c",icon:3,name:"策尔",engName:"Cir",type:"ConditionRune",value:300,prefix:"倦怠",
            affixesDesc:[{type:"condition",line:"触发"}], private:"private"},
        {id:2,key:"e",icon:4,name:"加尔",engName:"Gar",type:"EffectRune",value:25,suffix:"精准",
            affixesDesc:[{type:"effect",line:"基础 2%\r\n（溢出）"}]},
    ],
    gems:[{id:3,key:"ruby",icon:5,name:"红宝石",requireLv:30,
        affixesDesc:["防具: +120 点力量","首饰: 火抗","武器: x28% 火焰伤害增倍"],flavor:"private"}]
};
const condition = {type:"rune",key:"c",icon:3};
const effect = {type:"rune",key:"e",icon:4};
const ruby = {type:"gem",key:"ruby",icon:5};

test("socket dictionaries are shared, preserve each slot and never build a pair from two items", async () => {
    const item = (itemType, sockets) => ({name:"同名",itemType,sockets,mods:[]});
    const source = {gear:{0:item("Helm",[condition,effect]),1:item("ChestArmor",[ruby,ruby])}};
    const store = planner(source);
    store.data.zhCN_rune = inserts.runes;
    store.data.zhCN_gem = inserts.gems;
    const project = async () => (await importBuild(store,"test")).build;
    const valid = await project();
    assert.deepEqual(valid.source.issues, []);
    assert.deepEqual(valid.variants[0].source.gear, source.gear);
    assert.deepEqual(valid.gearSockets.runes[1].affixesDesc, inserts.runes[1].affixesDesc);
    assert.doesNotMatch(JSON.stringify(valid.gearSockets), /private/);
    for (const bad of [[effect,condition],[condition],[condition,ruby],[condition,{...effect,icon:3}],
        [condition,effect,effect],[{}],[{...condition,type:"other"}]]) {
        source.gear[0].sockets = bad;
        const partial = await project();
        assert(partial.source.issues.some(s => /插孔|符文|宝石/.test(s)));
        assert.deepEqual(partial.variants[0].source.gear[0].sockets, bad);
    }
    source.gear[0].sockets = [condition,effect];
    store.data.zhCN_rune = [...inserts.runes,inserts.runes[0]];
    const duplicate = await project();
    assert.deepEqual(duplicate.gearSockets.runes.map(r => r.key), ["e"]);
    assert(duplicate.source.issues.some(s => s.includes("符文")));
    store.data.zhCN_rune = [...inserts.runes,{...inserts.runes[0],key:"other"}];
    const duplicateId = await project();
    assert.deepEqual(duplicateId.gearSockets.runes.map(r => r.key), ["e"]);
    assert(duplicateId.source.issues.some(s => s.includes("符文")));
    delete store.data.zhCN_rune;
    store.dataUrls.zhCN_rune=catalogURL("rune");
    const partial = (await importBuild(store,"test",undefined, async () => {throw Error("offline");})).build;
    assert.deepEqual(partial.gearSockets.gems, valid.gearSockets.gems);
    assert.deepEqual(partial.gearSockets.runes, []);
    assert(partial.source.issues.some(s => s.includes("符文")));
});

test("talisman lookup is shared with item effects and retains same-art ambiguity", async () => {
    const gear = {0:{name:"头",itemType:"Helm",mods:[],horadric:{key:"x",rolls:[1]}}};
    const source={gear,charms:[{type:"HoradricSeal",key:"s",icon:1,mods:[]},
        {type:"Charm",key:"c",icon:2,mods:[{name:"A",value:1}]}]};
    const store=planner(source);
    store.dataUrls.zhCN_talisman=catalogURL("talisman");
    const seal={key:"s",type:"HoradricSeal",id:1,icon:1,name:"同名封印"};
    const data={seal:[seal,{...seal,key:"other",id:2}],
        charm:[{key:"c",id:3,type:"Charm",icon:2,name:"神符",set:"set",flavor:"private"}],
        affixes:{charm:[{key:"A",id:4,descTpl:"词条",other:"private"}]},
        itemSets:{set:{id:5,name:"套装",bonuses:[{required:2,affix:"buff",affixesDesc:["效果"]}]}},
        horadric:{affixes:[{key:"x",id:6,kind:"setCount",setKey:"set"}]}};
    const calls=[];
    const fetch=async url => {calls.push(url);return {ok:true,json:async()=>data};};
    const {build}=await importBuild(store,"test",undefined,fetch);
    assert.deepEqual(calls,[catalogURL("talisman")]);
    assert.equal(build.gearEffects.horadric.x.id,6);
    const c=build.charmCatalog;
    assert.equal(c.seal.length,1);
    assert.equal(c.seal[0].sharedIdentity,true);
    assert.equal(c.itemSets.set.bonuses[0].required,2);
    assert.equal(c.affixes.charm[0].descTpl,"词条");
    assert.doesNotMatch(JSON.stringify(c),/private/);
});

test("empty socket arrays neither request catalogs nor prove any game socket state", async () => {
    const store=planner({gear:{0:{name:"头",itemType:"Helm",sockets:[],mods:[]}},charms:[{},{}]});
    for(const name of ["talisman","rune","gem"])store.dataUrls["zhCN_"+name]=catalogURL(name);
    const calls=[];
    const {build}=await importBuild(store,"test",undefined,async url=>{calls.push(url);return {ok:false};});
    assert.deepEqual(calls,[]);
    assert.equal(build.gearSockets,undefined);
    assert.equal(build.charmCatalog,undefined);
});

test("gear effects keep exact source keys, value ranges and choice groups once across variants", async () => {
    const gear = {
        0:{type:"legendary", key:"main", name:"同名", transfiguredAspect:"second",
            horadric:{key:"seal", rolls:[1]}, mods:[]},
        1:{type:"uniqueItem", key:"unique", name:"同名", mods:[]},
        2:{type:"legendary", key:"2", name:"泛用", mods:[]},
    };
    const store = planner({gear});
    store.data.d4_build_test.data.variants.push({gear});
    const main = {id:1, key:"main", name:"同名", affixesDesc:"{c_random}[100 - 150]%{/c}，代价 100%"};
    const second = {...main, id:2, key:"second", affixesDesc:"另一效果"};
    const unique = {id:3, key:"unique", name:"同名", affixesDesc:["第一行","第二行"],
        affixChoices:[{family:100, options:[{key:"A"},{key:"B"}]}], implicits:["life"]};
    const seal = {id:4, key:"seal", kind:"seal", setKey:"set", descTpl:"+{h0} 怒气上限",
        condition:{id:829,param:5,value:2,setKey:"set"}, slots:[{attribute:0,multiplier:100,suffix:"%"}],
        attributes:[{id:164,ranges:[[800,0.054,0.11,0.108,0.22]]}]};
    const set = {id:5, name:"套装", bonuses:[{required:2, affix:"X", affixesDesc:["条件","效果"]}]};
    store.data.zhCN_aspect = [main, second, {...main,key:"2"}, {...main,key:"unused"}];
    store.data.zhCN_uniqueItem = [{...unique,flavor:"unrelated"}];
    store.data.zhCN_talisman = {horadric:{affixes:[seal]}, itemSets:{set, unused:set}};
    store.dataUrls.zhCN_horadricPower = catalogURL("horadricPower");
    const requests = [];
    const {build} = await importBuild(store, "test", undefined, async url => requests.push(url));
    assert.deepEqual(requests, []);
    assert.deepEqual(build.gearEffects, {aspect:{main,second}, uniqueItem:{unique},
        horadric:{seal}, itemSets:{set}, horadricPower:{}});
    for (const v of build.variants) assert.deepEqual(v.source.gear, gear);
    assert.deepEqual(build.source.issues, []);
});

test("optional lookups never invent URLs, share a deadline and request legacy powers only on a miss", async () => {
    const gear = {0:{type:"legendary", key:"main", name:"同名", horadric:{key:"old"}}};
    const store = planner({gear});
    const requests = [];
    const legacy = {id:8, key:"old", name:"旧键", ranks:5, desc:["原始条件"], type:"Arcana"};
    const fetch = async (url, options) => {
        requests.push([url, options]);
        if (url === catalogURL("aspect")) throw Error("offline");
        return {ok:true, json:async () => url === catalogURL("talisman")
            ? {horadric:{affixes:[]}} : [legacy]};
    };
    const old = await importBuild(store, "test", undefined, fetch);
    assert.equal(old.build.gearEffects, undefined);
    assert.deepEqual(old.build.source.issues, []);
    assert.deepEqual(requests, []);
    for (const kind of ["aspect","uniqueItem","talisman","horadricPower"]) {
        store.dataUrls["zhCN_"+kind] = catalogURL(kind);
    }
    const {build} = await importBuild(store, "test", undefined, fetch);
    assert.deepEqual(requests.map(([url]) => url), ["aspect","talisman","horadricPower"].map(catalogURL));
    for (const [,options] of requests) {
        assert.equal(options.signal, requests[0][1].signal);
        assert.equal(options.credentials, "omit");
        assert.equal(options.redirect, "error");
    }
    assert.deepEqual(build.gearEffects.horadricPower, {old:legacy});
    assert.deepEqual(build.gearEffects.aspect, {});
    assert.deepEqual(build.variants[0].source.gear, gear);
    assert.match(build.source.issues.join(" "), /装备效果目录/);
});

test("a legacy item with only a key can use its own cached record without a derived URL", async () => {
    const gear = {0:{key:"U", name:"同名"}};
    const store = planner({gear});
    const item = {key:"U", id:3, name:"同名", affixesDesc:["原文"]};
    store.data.zhCN_uniqueItem = [item];
    const requests = [];
    const {build} = await importBuild(store, "test", undefined, async url => requests.push(url));
    assert.deepEqual(requests, []);
    assert.deepEqual(build.source.issues, []);
    assert.deepEqual(build.gearEffects.uniqueItem, {U:item});
    assert.deepEqual(build.gearEffects.aspect, {});
    assert.deepEqual(build.variants[0].source.gear, gear);
});

test("ambiguous or oversized optional effects leave the original choices intact", async () => {
    const store = planner({gear:{0:{type:"legendary", key:"A", name:"甲"}}});
    const aspect = {key:"A", id:10, name:"甲", affixesDesc:"同名"};
    store.data.zhCN_aspect = [aspect, {...aspect,id:11}];
    const duplicate = await importBuild(store, "test");
    assert.equal(duplicate.build.gearEffects, undefined);
    assert.match(duplicate.build.source.issues.join(" "), /装备效果目录/);
    store.data.zhCN_aspect = [{...aspect,affixesDesc:"码".repeat(1_340_000)}];
    const {build} = await importBuild(store, "test");
    assert.equal(build.gearEffects, undefined);
    assert.equal(build.variants[0].source.gear[0].key, "A");
    assert.match(build.source.issues.join(" "), /装备效果目录超过/);
});

test("class choices project only referenced definitions and keep the raw weapon slot", async () => {
    const key = "Barbarian_WeaponExpertise_2HPolearm";
    const source = {expertise:[key],equipSkills:[{key:"barbarian_whirlwind",arsenal:"auto",
        arsenalOptions:["auto","dual","blunt","slash"], icon:7, rank:1, mods:[]}, {arsenal:null}]};
    const store = planner(source);
    store.data.zhCN_expertise = [{char:"Rogue", key,name:"错误职业"},
        {char:"Barbarian",key,name:"长柄武器专精",ranks:10,desc:"private"},
        {char:"Barbarian",key:"other",name:"private"}];
    store.data.zhCN_skills.push({char:"Barbarian", id:99,key:"barbarian_whirlwind", name:"旋风斩",
        icon:7, arsenalOptions:["auto","dual","blunt","slash"], requirements:"需要装备任意兵器类武器",
        mods:[{engName:"Tornado",icon:1,desc:"private"}]});
    const {build} = await importBuild(store, "test");
    assert.deepEqual(build.classCatalog, {char:"Barbarian",
        expertise:[{char:"Barbarian",key,name:"长柄武器专精",ranks:10}],
        skills:[{char:"Barbarian",id:99,key:"barbarian_whirlwind",name:"旋风斩",icon:7,
            arsenalOptions:["auto","dual","blunt","slash"], requirements:"需要装备任意兵器类武器",
            mods:[{engName:"Tornado",icon:1}]}]});
    assert.deepEqual(build.variants[0].source.equipSkills, source.equipSkills);
    store.data.zhCN_expertise.push(store.data.zhCN_expertise[1]);
    const duplicate = (await importBuild(store,"test")).build;
    assert.deepEqual(duplicate.classCatalog.expertise, []);
    assert.ok(duplicate.source.issues.some(s=>s.includes("职业机制")));
    delete store.data.zhCN_expertise;
    const offline = (await importBuild(store,"test",undefined,async () => { throw Error("offline"); })).build;
    assert.deepEqual(offline.variants[0].source.expertise, [key]);
    assert.deepEqual(offline.classCatalog.skills, build.classCatalog.skills);
    assert.deepEqual(offline.classCatalog.expertise, []);
});


test("weapon definitions come from the directory even when missing or conflicting", async () => {
    const slot = {key:"barbarian_whirlwind", arsenal:"blunt", arsenalOptions:["auto","dual","blunt","slash"]};
    const store = planner({equipSkills:[slot, {}, {}, {}, {}, {}]});
    const row = {char:"Barbarian", key:slot.key, id:206435, name:"旋风斩", icon:3374508764};
    store.data.zhCN_skills = [row];
    const project = async () => {
        const {build} = await importBuild(store, "test");
        assert.deepEqual(build.variants[0].source.equipSkills[0], slot);
        return build.classCatalog.skills[0];
    };
    const missing = await project();
    assert.equal(missing.arsenalOptions, null);
    assert.equal(missing.requirements, null);
    Object.assign(row, {arsenalOptions:["dual"], requirements:"需要双持型武器"});
    const conflict = await project();
    assert.deepEqual(conflict.arsenalOptions, ["dual"]);
    assert.equal(conflict.requirements, "需要双持型武器");
});

test("tree rewards, branch names and non-arsenal bar slots are independent of class choices", async () => {
    const first = {key:"barbarian_rallying_cry", icon:12, rank:4, mods:["Longer"]};
    const store = planner({skill:{"123":4,"123_501":1,"999":0},
        equipSkills:[first, {}, {}, {}, {}, {key:"barbarian_war_cry",icon:3}]});
    store.data.zhCN_skills = [
        {char:"Barbarian",id:123,key:first.key,icon:1,name:"集结呐喊",
            mods:[{id:501,name:"延长",engName:"Longer",desc:"private",icon:12}]},
        {char:"Barbarian",id:456,key:"barbarian_war_cry",icon:3,name:"战吼"},
        {char:"Barbarian",id:999,key:"unused",icon:4,name:"未选"},
        {char:"Rogue",id:123,key:first.key,icon:1,name:"异职业"},
    ];
    const branch = {id:11,pos:{x:22,y:11},reward:{id:123,mod:501,ranks:1}};
    store.data.zhCN_skilltree.Barbarian.nodes.push(branch);
    const project = async () => (await importBuild(store, "test")).build;
    const source = await project();
    const catalog = source.classCatalog;
    assert.equal(catalog.skills.length, 2);
    assert.deepEqual(catalog.expertise, []);
    assert.equal(catalog.skills[0].node, 10);
    assert.deepEqual(catalog.skills[0].mods, [{id:501,name:"延长",engName:"Longer",icon:12,node:11}]);
    assert.equal(catalog.skills[1].node, undefined);
    assert.equal(source.variants[0].source.equipSkills[0].rank, 4);
    store.data.zhCN_skilltree.Barbarian.nodes.push({...branch,id:12});
    const ambiguous = await project();
    assert.equal(ambiguous.classCatalog.skills[0].mods[0].node, undefined);
    assert.equal(ambiguous.variants[0].unmatched, 1);
    assert.deepEqual(ambiguous.variants[0].nodes.map(n=>n.id), [10]);
    delete store.data.zhCN_skilltree;
    const detached = await project();
    assert.equal(detached.classCatalog.skills[0].key, first.key);
    assert.equal(detached.classCatalog.skills[0].node, undefined);
    assert.deepEqual(detached.hubs, []);
    delete store.data.zhCN_skills;
    const missing = await project();
    assert.deepEqual(missing.classCatalog.skills, []);
    assert.deepEqual(missing.variants[0].source.equipSkills[0], first);
    assert(missing.source.issues.some(s => s.includes("技能")));
});

test("one war plan catalog serves all variants, with branch-local IDs and no inferred order", async () => {
    const picks = {Warplans_Helltide:{550:1}, Warplans_BossLair:{550:1}};
    const store = planner({warplan:{}});
    store.data.d4_build_test.data.variants.push({warplan:picks}, {warplan:null});
    store.dataUrls.zhCN_warplan = catalogURL("warplan");
    store.data[catalogURL("warplan")] = warplanTrees();
    const {build} = await importBuild(store, "test");
    assert.deepEqual(build.source.issues, []);
    assert.equal(build.source.catalogs.warplan, catalogURL("warplan"));
    assert.deepEqual(build.variants.map(v => v.source.warplan), [{},picks,null]);
    assert.deepEqual(build.warplanCatalog.map(b => [b.key,b.nodes[0].id,b.nodes[0].name]), [
        ["Warplans_Helltide",550,"地狱奖赏"], ["Warplans_BossLair",550,"炼狱欺诈"]
    ]);
    assert.deepEqual(build.warplanCatalog[0].edges, [[565,764],[764,550]]);
    assert.equal(build.warplanCatalog[0].nodes[2].noCost, true);
    assert.equal(build.warplanCatalog[0].nodes[0].x, -800);
    assert.equal(build.warplanCatalog[0].nodes[0].y, -720);
    assert.doesNotMatch(JSON.stringify(build.variants), /warplanCatalog|warplanOrder/i);
    assert.doesNotMatch(JSON.stringify(build), /private/);
});

test("war plan failures preserve raw choices, skills and other branches", async () => {
    const warplan = {Warplans_Helltide:{550:1}, Warplans_BossLair:{550:1}, New:{999:1}};
    const store = planner({warplan, skill:{123:2}});
    const requests = [];
    const {build} = await importBuild(store, "test", undefined, async url => {
        requests.push(url);
        throw Error("offline");
    });
    assert.deepEqual(requests, [catalogURL("warplan")]);
    assert.equal(build.warplanCatalog, undefined);
    assert.deepEqual(build.variants[0].source.warplan, warplan);
    assert.equal(build.variants[0].totalPoints, 2);
    assert.deepEqual(build.source.issues, ["战争计划目录缺失或布局异常"]);
    for (const corrupt of [
        a => a.push(a[0]), a => a[0].nodes[0].id = 565, a => a[0].connections[1].node2 = 550,
        a => a[0].nodes[0].pos = null, a => a[0].connections.pop(), a => a[0].rulesVersion = 3
    ]) {
        const trees = warplanTrees();
        corrupt(trees);
        store.data.zhCN_warplan = trees;
        const {build} = await importBuild(store, "test");
        assert.deepEqual(build.warplanCatalog.map(b => b.key), ["Warplans_BossLair"]);
        assert.deepEqual(build.variants[0].source.warplan, warplan);
        assert.match(build.source.issues.join(" "), /战争计划目录/);
        assert.match(build.source.issues.join(" "), /分支未解析 · New/);
    }
});

test("unknown IDs, root picks and invalid ranks cannot silently produce a complete cache", async () => {
    for (const choice of [{999:1}, {565:1}, {550:2}, {550:0.5}, {550:"1"}, null]) {
        const warplan = {Warplans_Helltide:choice};
        const store = planner({warplan});
        store.data.zhCN_warplan = warplanTrees();
        const {build} = await importBuild(store, "test");
        assert.match(build.source.issues.join(" "), /方案 1 · 战争计划/);
        assert.deepEqual(build.variants[0].source.warplan, warplan);
    }
});

test("unknown slots cannot be inferred from a known weapon type, and unknown keys remain addressable", async () => {
    const gear = {99:{name:"未知", itemType:"Sword"}, 5:{name:"已知", itemType:"Sword", mods:[{name:"gone"}]}};
    const {build} = await importBuild(planner({gear}), "test");
    assert.deepEqual(build.variants[0].source.gear, gear);
    assert.deepEqual(build.variants[0].gearAffixes, [{slot:"剑", name:"已知", labels:[], unresolved:1}]);
    assert.match(build.source.issues.join(" "), /部位.*99/);
    assert.match(build.source.issues.join(" "), /词缀键.*5/);
});

const mixed = {
    gear: {0:{name:"主宰的威能", mods:[{name:"A", value:100}]}},
    skill: {123:2}, paragon: {start:{index:0, data:["0_0_Generic_Socket"], glyph:{"0_0_Generic_Socket":"one"}}}
};

test("a heading list replaced by the actual plan is never sent as a complete import", async () => {
    const ready = planner({...mixed, name:"就绪"});
    const heading = planner({name:"尚未加载"});
    const {build} = await importBuild(heading, "test", undefined, undefined,
        ms => ms < 500 ? heading : ready);
    assert.equal(build.variants[0].name, "就绪");
    assert.equal(build.variants[0].nodes.length, 1);
    assert.deepEqual(build.source.issues, []);
    for (const stub of [{}, {name:"仅标题"}, {skill:{}, gear:{}, paragon:{}}]) {
        assert.match((await importBuild(planner(stub), "test")).error, /变体/);
    }
});

test("WebView waits for delayed directories even if the plan is already populated", async () => {
    const ready = planner(mixed);
    const pending = {data: {d4_build_test:ready.data.d4_build_test, zhCN_skills:[], zhCN_skilltree:{}}};
    const {build} = await importBuild(pending, "test", undefined, undefined,
        ms => ms < 750 ? pending : ready);
    assert.deepEqual(build.source.issues, []);
    assert.deepEqual(build.variants[0].gearAffixes[0].labels, ["护甲值"]);
    assert.equal(build.variants[0].nodes.length, 1);
    assert.equal(build.variants[0].paragon.length, 1);
});

test("a slow page still leaves enough time for concurrent catalog requests and partial import", async () => {
    const ready = planner(mixed);
    delete ready.data.zhCN_affix;
    let elapsed = 0;
    const {build} = await importBuild({}, "test", undefined, undefined, ms => {
        elapsed = ms;
        return ms < 29500 ? {} : ready;
    });
    assert.equal(elapsed, 30000);
    assert.match(build.source.issues.join(" "), /词缀目录/);
    assert.equal(build.variants[0].totalPoints, 2);
    assert.equal(build.variants[0].paragon.length, 1);
});

for (const kind of ["skilltree", "skills", "affix", "paragon"]) {
    test("failure of " + kind + " leaves independent projections and source data available", async () => {
        const store = planner(mixed);
        delete store.data[kind === "paragon" ? catalogURL(kind) : "zhCN_" + kind];
        const requests = [];
        const {build} = await importBuild(store, "test", undefined, async (url, options) => {
            requests.push([url, options.credentials, options.redirect]);
            throw Error("offline");
        });
        assert.deepEqual(requests, [[catalogURL(kind), "omit", "error"]]);
        assert.equal(build.source.issues.length, 1);
        const [v] = build.variants;
        assert.deepEqual(v.source, {number:1, name:null, ...mixed});
        assert.equal(v.totalPoints, kind === "skilltree" ? 0 : 2);
        assert.equal(build.hubs.length, kind === "skilltree" ? 0 : 6);
        assert.equal(v.gearAffixes[0].unresolved, kind === "affix" ? 1 : 0);
        assert.equal(v.paragonTopologyComplete, kind !== "paragon");
        if (kind !== "paragon") assert.equal(v.paragon[0].glyphs[0].rank, null);
    });
}

test("bad cached layouts and untrusted URLs do not block valid equipment", async () => {
    const store = planner(mixed);
    store.data[catalogURL("paragon")].Barbarian.board.start.data.pop();
    delete store.data.zhCN_skills;
    store.dataUrls.zhCN_skills = "https://other.invalid/data/d4/1/skills_zhCN.json";
    let called = false;
    const {build} = await importBuild(store, "test", undefined, async () => { called = true; });
    assert.equal(called, false);
    assert.equal(build.paragonCatalogComplete, false);
    assert.equal(build.source.issues.length, 2);
    assert.deepEqual(build.variants[0].gearAffixes[0].labels, ["护甲值"]);
});

test("unknown class preserves the source without borrowing another class's skill templates", async () => {
    const store = planner(mixed);
    store.data.d4_build_test.data.char = "NewClass";
    const {build} = await importBuild(store, "test");
    assert.equal(build.class, "NewClass");
    assert.deepEqual(build.hubs, []);
    assert.ok(build.source.issues.length);
    assert.deepEqual(build.variants[0].source.skill, mixed.skill);
    assert.deepEqual(build.variants[0].gearAffixes[0].labels, ["护甲值"]);
});

test("legacy single plans import but a heading summary alone is not a plan", async () => {
    const store = planner({});
    const raw = store.data.d4_build_test.data;
    raw.variants = [];
    raw.equipSkills = [{key:"summary"}];
    assert.match((await importBuild(store, "test")).error, /变体/);
    Object.assign(raw, mixed);
    const {build} = await importBuild(store, "test");
    assert.equal(build.variants.length, 1);
    assert.deepEqual(build.variants[0].source.gear, mixed.gear);
    assert.doesNotMatch(JSON.stringify(build), /private/);
});

test("private, deleted and oversize imports fail explicitly", async () => {
    for (const overrides of [{deleted:true}, {is_public:false}, {is_public:undefined}]) {
        const store = planner({});
        Object.assign(store.data.d4_build_test.data, overrides);
        assert.match((await importBuild(store, "test")).error, /未公开/);
    }
    const store = planner({filters:[{config:"码".repeat(1_340_000)}]});
    assert.match((await importBuild(store, "test")).error, /大小限制/);
});

test("missing source revision uses the same content digest as the inventory", async () => {
    const store = planner(mixed);
    const raw = store.data.d4_build_test.data;
    delete raw._updateTime;
    delete raw.season;
    delete raw.d4DataChannel;
    const {build} = await importBuild(store, "test");
    const hash = require("node:crypto").createHash("sha256").update(JSON.stringify(raw.variants)).digest("hex");
    assert.equal(build.source.revision, hash.slice(0, 16));
    assert.equal(build.source.season, null);
    assert.equal(build.source.channel, null);
});

// Point this at the private 01 capture directory to check every original
// projection and source module without distributing the planner payloads.
if (process.env.HONGHUD_PLANNER_FIXTURES) {
    const {builds} = require("../integration/highlight-inventory.cjs");
    const catalogs = require(require("node:path").resolve(process.env.HONGHUD_PLANNER_FIXTURES, "dirs.json"));
    const talisman = catalogs.zhCN_talisman;
    for (const id of builds) test("offline 01 capture " + id, async () => {
        const {sample, result} = await replay(process.env.HONGHUD_PLANNER_FIXTURES, id);
        assert.ok(Buffer.byteLength(JSON.stringify(result)) < 4_000_000);
        const {source, variants, warplanCatalog, gearEffects, gearMods, classCatalog, gearSockets, charmCatalog, mercenaryCatalog, ...build} = result.build;
        const merc = require("../baselines/mercenary-11.json");
        assert.deepEqual(sample.variants.map(v => v.mercenary), merc.plans.find(p => p.bd === id).choices);
        const hasMercenary = sample.variants.some(v => Object.keys(v.mercenary || {}).length);
        assert.deepEqual(mercenaryCatalog, hasMercenary ? merc.catalog : undefined);
        assert.equal(classCatalog.char, build.class);
        const choices = new Set(sample.variants.flatMap(v => v.expertise.flat()));
        assert.deepEqual(classCatalog.expertise.map(e => e.key).sort(), [...choices].sort());
        for (const e of classCatalog.expertise) {
            const raw = catalogs.zhCN_expertise.find(r => r.char === build.class && r.key === e.key);
            assert.ok(raw);
            for (const [k,v] of Object.entries(e)) assert.deepEqual(v, raw[k]);
        }
        for (const slot of sample.variants.flatMap(v => v.equipSkills)) {
            if (slot.arsenalOptions == null) continue;
            const directory = catalogs.zhCN_skills.find(s => s.char === build.class && s.key === slot.key);
            const projected = classCatalog.skills.find(s => s.key === slot.key);
            assert.deepEqual(projected.arsenalOptions, directory.arsenalOptions);
            assert.equal(projected.requirements, directory.requirements);
        }
        const items = sample.variants.flatMap(v => Object.values(v.gear));
        for (const kind of ["rune","gem"]) {
            const needed = items.some(item => item.sockets?.some(socket => socket.type === kind));
            const raw = needed ? catalogs["zhCN_"+kind] : [];
            const rows = gearSockets[kind+"s"];
            assert.equal(rows.length,raw.length);
            for (const row of rows) {
                const source = raw.find(r => r.key === row.key);
                for (const [k,v] of Object.entries(row)) assert.deepEqual(v,source[k]);
            }
            for (const socket of items.flatMap(item => item.sockets ?? []).filter(s => s.type === kind)) {
                const r = rows.find(r => r.key === socket.key);
                assert.equal(r.icon,socket.icon);
            }
        }
        for (const [index,v] of sample.variants.entries()) {
            for (const [i,item] of v.charms.entries()) {
                if (!item.key) continue;
                const kind = i === 0 ? "seal" : "charm";
                const row = charmCatalog[kind].find(c => c.key === item.key);
                const raw = talisman[kind].find(c => c.key === item.key);
                assert.equal(row.icon,item.icon);
                assert.equal(row.type,item.type);
                assert.deepEqual(variants[index].source.charms[i], item);
                const {sharedIcon,sharedIdentity,...fields} = row;
                const same = talisman[kind].filter(c => c.type === item.type && c.icon === item.icon);
                assert.equal(sharedIcon, same.length > 1);
                assert.equal(sharedIdentity, same.some(c => c.key !== row.key && c.name === row.name));
                for (const [k,val] of Object.entries(fields)) assert.deepEqual(val,raw[k]);
                if (row.set) assert.deepEqual(charmCatalog.itemSets[row.set].bonuses,talisman.itemSets[row.set].bonuses);
                const compare = (projected,table,key) => {
                    const entry = projected.find(r => r.key === key);
                    const actual = table.find(r => r.key === key);
                    for (const [k,val] of Object.entries(entry)) assert.deepEqual(val,actual[k]);
                };
                for (const m of item.mods ?? []) compare(charmCatalog.affixes[kind],talisman.affixes[kind],m.name);
                if (item.horadric) compare(charmCatalog.horadric,talisman.horadric.affixes,item.horadric.key);
            }
        }
        const used = new Set(items.flatMap(g => g.mods.map(m => m.name)));
        const selected = catalogs.zhCN_affix.filter(row => used.has(row.key));
        assert.deepEqual(Object.keys(gearMods || {}).sort(), selected.map(e => e.key).sort());
        for (const row of selected) {
            const entry = gearMods[row.key];
            assert.equal(entry.snoAffix, row.id);
            assert.ok(entry.label);
            assert.equal(entry.tempered, row.tempered);
            assert.equal(entry.descTpl, row.descTpl);
            if (row.tempered) {
                assert.equal(entry.groupName, row.groupName);
                assert.deepEqual(entry.itemType, row.itemType);
                assert.deepEqual(entry.charType, row.charType);
            }
        }
        const keys = new Set(items.flatMap(g => [g.key, g.transfiguredAspect, g.horadric?.key]));
        const sets = new Set(talisman.horadric.affixes.filter(row => keys.has(row.key)).map(row => row.setKey));
        for (const [kind, rows] of Object.entries({
            aspect:catalogs.zhCN_aspect, uniqueItem:catalogs.zhCN_uniqueItem,
            horadric:talisman.horadric.affixes, horadricPower:catalogs.zhCN_horadricPower,
        })) {
            const wanted = rows.filter(r => keys.has(r.key));
            assert.deepEqual(Object.keys(gearEffects[kind]).sort(), wanted.map(r => r.key).sort());
            for (const row of wanted) {
                const actual = gearEffects[kind][row.key];
                for (const [field, value] of Object.entries(actual)) assert.deepEqual(value, row[field]);
                assert.deepEqual(actual.affixesDesc, row.affixesDesc);
                if (kind === "horadric") assert.deepEqual(actual, row);
            }
        }
        assert.deepEqual(Object.keys(gearEffects.itemSets).sort(), [...sets].sort());
        for (const key of sets) assert.deepEqual(gearEffects.itemSets[key].bonuses, talisman.itemSets[key].bonuses);
        if (id === "25BM") {
            const helm = variants[4].source.gear[0];
            const aspect = gearEffects.aspect[helm.key];
            const seal = gearEffects.horadric[helm.horadric.key];
            assert.equal(aspect.id, 1746093);
            assert.match(aspect.affixesDesc, /\[100 - 150\]%.*闪避.*100%/);
            assert.equal(seal.id, 2568349);
            assert.deepEqual(helm.horadric.rolls, [1]);
            assert.deepEqual(seal.attributes[0].ranges.at(-1), [800, 0.054, 0.11, 0.108, 0.22]);
            assert.deepEqual(seal.condition, {id:829,param:2292501,value:2,setKey:"Talisman_Barb_01"});
            const set = gearEffects.itemSets[seal.setKey];
            assert.equal(set.id, seal.condition.param);
            assert.deepEqual(set.bonuses.map(b => b.required), [2,3,5]);
        }
        const hasPlan = sample.variants.some(v => Object.keys(v.warplan).length);
        if (hasPlan) {
            assert.equal(warplanCatalog.length, 9);
            assert.equal(warplanCatalog.flatMap(b => b.nodes).length, 157);
            assert.equal(warplanCatalog.flatMap(b => b.edges).length, 168);
            const city = warplanCatalog.find(b => b.key === "Warplans_Undercity");
            assert.equal(city.nodes.find(n => n.id === 551).name, "饰品日");
            assert.ok(city.edges.some(([a,b]) => a === 549 && b === 551));
        } else assert.equal(warplanCatalog, undefined);
        assert.equal(source.issues.length, ({"25GM":2, "26b0":1})[id] ?? 0);
        assert.equal(Object.keys(source.catalogs).length, 15);
        const projected = variants.map(({source, ...v}, index) => {
            const {desc, guideSections, video, filters, name, ...structured} = sample.variants[index];
            assert.deepEqual(source, {number:index+1, name:name ?? null, ...structured,
                filters:filters.map(({title, config}) => ({title, config}))});
            return v;
        });
        assert.deepEqual({...build, variants:projected}, sample.imported.build);
    });
}
