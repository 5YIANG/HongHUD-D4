const assert = require("node:assert/strict");
const {test} = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const read = name => fs.readFileSync(path.join(__dirname, "../..", name));
const pack = read("data/import-enUS.json.gz").toString("base64");
function panel(language) {
    const make=()=>({
        children:[],dataset:{},classList:{toggle(){}},style:{setProperty(key,value){this[key]=value;}},
        get firstElementChild(){return this.children[0];},
        get childNodes(){return this.children;},
        append(...kids){this.children.push(...kids);},
        replaceChildren(...kids){this.children=kids;},
        setAttribute(){},remove(){},focus(){}
    });
    const elements=Object.fromEntries(Array.from(read("src/desktop/web/panel.html").toString().matchAll(/ id="([^"]+)"/g),
        match=>[match[1],make()]));
    const select=elements["game-language"];
    select.value="zhCN";
    select.disabled=true;
    const messages=[];
    const context=vm.createContext({
        overlayStates:{},URL,Blob,Response,DecompressionStream,atob,
        document:{getElementById:id=>elements[id],querySelectorAll:()=>[],createElement:make,createTextNode:s=>s},
        window:{matchMedia:()=>({matches:true,addEventListener(){}}),ipc:{postMessage:s=>messages.push(JSON.parse(s))}},
        localStorage:{getItem:()=>language,setItem:(_,v)=>{language=v;}}
    });
    vm.runInContext(read("src/desktop/web/panel.js").toString(),context);
    return {context,select,messages,language:()=>language,make};
}
function text(el) {
    return typeof el==="string"?el:[el.textContent||"",...el.children.map(text)].join("");
}

test("English rolls, sockets and powers leave Chinese selection and highlighter labels intact",async()=>{
    const {context:c,select,messages,language,make}=panel();
    await c.loadLanguagePack(pack);
    assert.equal(select.disabled,false);
    const item={slot:"头盔",name:"主宰的威能",labels:["生命上限"]};
    const source={name:item.name,key:"Affix_legendary_generic_117",type:"legendary",itemType:"Helm",
        mods:[{name:"S04_Life",value:1450}],sockets:[{type:"rune",key:"S15_Rune_Condition_Amn",icon:1}]};
    const guide={bd:"25BM",title:"开荒 Build",coreAffixes:["生命上限"],
        gearEffects:{aspect:{[source.key]:{name:item.name,affixesDesc:"护甲值"}}},
        gearMods:{S04_Life:{label:"生命上限",descTpl:"+[{VALUE}] 生命上限"}},
        gearSockets:{runes:[{key:source.sockets[0].key,name:"安姆",icon:1}]}};
    const v={source:{gear:{0:source}},name:"作者自定义名称"};
    const before=JSON.stringify([guide,v]);
    const card=()=>{const target=make(); c.itemCard(item,false,guide,v,target);return text(target);};
    assert.match(card(),/主宰的威能.*1,450 生命上限/);
    select.value="enUS"; select.onchange();
    const display=card();
    assert.match(display,/Juggernaut's Aspect/);
    assert.match(display,/1,450 Maximum Life/);
    assert.match(display,/Total Armor/);
    assert.match(display,/Amn/);
    const box=c.affixBox("生命上限",guide,false,"Maximum Life");
    assert.ok(box.firstElementChild.checked);
    box.firstElementChild.onchange();
    assert.equal(messages.at(-1).core_affix,"生命上限");
    assert.equal(language(),"enUS");
    assert.equal(c.itemName(item,{key:"unknown",type:"legendary"}),item.name);
    select.value="zhCN";select.onchange();
    assert.match(card(),/主宰的威能/);
    assert.equal(JSON.stringify([guide,v]),before);
});

test("persisted English resolves skill modifiers by parent and ID, boards, glyphs, mercenaries and war nodes",async()=>{
    const {context:c}=panel("enUS");
    await c.loadLanguagePack(pack);
    const base={id:296998,name:"陨石术",val1:[11,22],val2:[33,44],mods:[{id:2686060809,name:"流星"}]};
    assert.equal(c.skillText(base).name,"Meteor");
    assert.match(c.skillDescription(c.skillText(base),2),/22%/);
    assert.equal(c.skillText(base,2686060809).name,"Shooting Star");
    assert.equal(base.mods[0].name,"流星");
    vm.runInContext('build={class:"Sorcerer"}',c);
    assert.equal(c.glyphName({name:"战术家"}),"Tactician");
    assert.equal(c.glyphName({name:"加固"}),"Reinforced");
    vm.runInContext('build={class:"Druid"}',c);
    assert.equal(c.glyphName({name:"保护者"}),"Protector");
    vm.runInContext('build={class:"Sorcerer"}',c);
    assert.equal(c.glyphName({name:"未确认"}),"未确认");
    assert.equal(c.boardName("Paragon_Sorc_08"),"Enchantment Master");
    assert.equal(c.localized("mercenary","Mercenary_ShieldBearer",{}).name,"Raheir");
    assert.equal(c.localized("war","Warplans_Whispers/562",{}).name,"Grim Retribution");
    assert.equal(c.localized("talisman","Talisman_Seal_Legendary",{}).name,"Legendary Horadric Seal");
});

test("invalid language resources preserve the original display",async()=>{
    const {context:c,select}=panel("enUS");
    await c.loadLanguagePack("not base64!");
    assert.equal(select.disabled,true);
    assert.equal(c.skillText({name:"陨石术",id:296998}).name,"陨石术");
});
