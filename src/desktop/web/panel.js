'use strict';
/* OVERLAY_STATES */
const $ = id => document.getElementById(id);
const send = message => window.ipc.postMessage(JSON.stringify(message));
const wide = window.matchMedia('(min-width:760px)');
const classes = {Barbarian:'野蛮人', Druid:'德鲁伊', Necromancer:'死灵法师', Rogue:'游侠', Sorcerer:'巫师', Spiritborn:'灵巫', Paladin:'圣骑士', Warlock:'术士'};
const stateId = Object.fromEntries(Object.entries(overlayStates).map(([name, [id]]) => [name, id]));
const states = Object.fromEntries(Object.values(overlayStates).map(([id, tone, label]) => [id, [tone, label]]));
let build = null;
let buildKey = null;
let classHints = [];
let variantIndex = 0;
let targetRevision=0;
function refreshTargetCards(){
  if(targetRevision)cacheTargetCards(targetRevision);
}
let offerTicket = null;
let category = 'gear';
let guidanceStatus = '';
let choices = {};
const tabs = [...document.querySelectorAll('[role=tab]')];
const pages = {
  gear: {key:'gearAffixes', title:'目标装备', unit:'件', empty:'此方案未配置目标装备。'},
  skills: {key:'nodes', title:'技能节点', unit:'个节点', empty:'此方案未配置技能加点。'},
  boards: {key:'paragon', title:'巅峰盘顺序', unit:'块', empty:'此方案未配置巅峰盘。'},
  merc: {title:'佣兵',unit:'人',empty:'此方案未配置佣兵。'},
  warplan: {title:'战争计划分支',unit:'个分支',empty:'此方案未配置战争计划。'}
};
const detail = document.createElement('section');
detail.className = 'gear-detail';
detail.id = 'target-detail';

function node(tag, text, cls) {
  const el = document.createElement(tag);
  el.textContent = text;
  if (cls) el.className = cls;
  return el;
}
// The shelf carries summaries only. Opening a guide goes back through
// native snapshot validation and the same overlay handoff as a new import.
let cards = [], onlyStars = false, managing = false, openingId = null;
// The host loads the local catalogs once, before restoring a saved build.
let artMeta = {}, trees = {}, skillBook = new Map();
let prismPools = new Map();
function loadCatalogs(meta, catalogs, skills, prisms) {
  const names = new Map(prisms?.items.map(item=>[item.snoItem,item.name]));
  prismPools = new Map(prisms?.entries.map(entry=>[entry.label,
    entry.snoItem.map(id=>({key:'prism-'+id,name:names.get(id)}))]));
  artMeta = meta;
  trees = catalogs;
  skillBook = new Map(skills.map(skill=>[skill.id,skill]));
}
// Localization is a read-only view. Do not translate persisted targets, the
// original author text, OCR strings, or labels sent back to the native host.
let englishPack = null, gameText = null;
async function loadLanguagePack(encoded,english) {
  const select=$('game-language');
  if(!select)return;
  try {
    const bytes=Uint8Array.from(atob(encoded),ch=>ch.charCodeAt(0));
    const stream=new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
    const pack=await new Response(stream).json();
    if(!pack?.skills || !pack.affix)throw Error('missing catalogs');
    englishPack=pack;
  } catch {
    if(!englishPack)$('game-language-help').textContent='英文游戏数据不可用，继续显示原文。';
    return;
  }
  select.disabled=false;
  select.onchange=()=>{
    if(typeof english==='boolean')send({gameLanguage:select.value});
    else try { localStorage.setItem('honghud-game-language',select.value); } catch {}
    gameText=select.value==='enUS'?englishPack:null;
    if(build){browse(category);refreshTargetCards();}
  };
  if(typeof english==='boolean')select.value=english?'enUS':'zhCN';
  else try { if(localStorage.getItem('honghud-game-language')==='enUS')select.value='enUS'; } catch {}
  if(select.value==='enUS'){
    gameText=englishPack;
    if(build){browse(category);refreshTargetCards();}
  }
}
function localized(kind,key,row) {
  const entry=gameText?.[kind]?.[key];
  return row&&entry?{...row,...entry}:row;
}
function itemName(item,src) {
  return gameText?.[src?.type==='uniqueItem'?'uniqueItem':'aspect']?.[src?.key]?.name || item.name;
}
function slotName(slot) {
  if(!gameText)return slot;
  if(/^武器 \d+$/.test(slot))return slot.replace('武器','Weapon');
  return ({头盔:'Helm',胸甲:'Chest Armor',手套:'Gloves',裤子:'Pants',靴子:'Boots',护符:'Amulet',
    戒指一:'Ring 1',戒指二:'Ring 2',剑:'Sword',双手剑:'Two-Handed Sword',锤:'Mace',双手锤:'Two-Handed Mace',
    斧:'Axe',双手斧:'Two-Handed Axe',法杖:'Staff',魔杖:'Wand',弓:'Bow',弩:'Crossbow',匕首:'Dagger',
    长柄武器:'Polearm',长杖:'Quarterstaff',法器:'Focus',图腾:'Totem',镰刀:'Scythe',双手镰刀:'Two-Handed Scythe',
    连枷:'Flail',盾牌:'Shield',剑刃戟:'Glaive'})[slot] || slot;
}
function skillText(base,mod) {
  const row=mod==null?base:base?.mods?.find(m=>m.id===mod);
  if(!row || !gameText)return row;
  const entry=gameText.skills[base.key||gameText.skillIds?.[base.id]];
  const text=mod==null?entry:entry?.mods?.find(m=>m.id===mod);
  if(!text)return row;
  const view={...row,...text};
  // Ranked templates and their parameters must travel together.
  if(text.desc && !text.rankedDesc)delete view.rankedDesc;
  return view;
}
function localizedRoll(entry,key,kind='affix',unranked=false) {
  const row=localized(kind,key,entry);
  if(row===entry || !row?.descTpl)return entry;
  const template=unranked?row.descTpl.replace(/\[\{VALUE\d*\}\]/gi,'—'):row.descTpl;
  const label=readable(template).replace(/\[[^\]\n]*\{VALUE\d*\}[^\]\n]*\]|\{VALUE\d*\}/gi,'')
    .replace(/^[ +%x×\t-]+|[ +%x×\t-]+$/g,'');
  return {...row,label:label||entry.label};
}
function artUrl(key) {
  return /^[a-zA-Z0-9-]+$/.test(key) ? 'http://hudart.localhost/'+key : '';
}
function art(key,cls,alt='') {
  const img = node('img','',cls);
  img.alt = alt;
  img.draggable = false;
  img.onerror = ()=>{img.hidden = true;};
  img.src = artUrl(key);
  return img;
}
$('boss-icon').src=artUrl('world-boss');
const classColors={Barbarian:'#B85C42',Druid:'#72966A',Necromancer:'#61AAA5',Rogue:'#9C739F',Sorcerer:'#6F9FCB',Spiritborn:'#59A98D',Paladin:'#D8B873',Warlock:'#9665C9'};
function tint(el,key){el.style?.setProperty('--class-color',classColors[key]||'#bd9460');}
function seal(key) {
  const badge=node('span','','seal');
  tint(badge,key);
  badge.append(art('class-'+key,'class-mark',classes[key]||key));
  return badge;
}

const gearTypes = {头盔:'Helm',胸甲:'ChestArmor',手套:'Gloves',裤子:'Legs',靴子:'Boots',护符:'Amulet',
  戒指一:'Ring',戒指二:'Ring',剑:'Sword',双手剑:'Sword2H',锤:'Mace',双手锤:'Mace2H',斧:'Axe',双手斧:'Axe2H',
  法杖:'Staff',魔杖:'Wand',弓:'Bow',弩:'Crossbow2H',匕首:'Dagger',长柄武器:'Polearm',长杖:'Quarterstaff',
  法器:'Focus',图腾:'DruidOffhand',镰刀:'Scythe',双手镰刀:'Scythe2H',连枷:'Flail',盾牌:'Shield',剑刃戟:'Glaive'};
const fixedSlots = {0:'头盔',1:'胸甲',2:'手套',3:'裤子',4:'靴子',8:'护符',9:'戒指一',10:'戒指二'};
const fixedIds = new Map(Object.entries(fixedSlots).map(([id,label])=>[label,id]));
const weaponIds = ['5','6','12','13'];
// The icon keys use the short names. Import snapshots also contain these aliases.
const weaponLabels = new Map(Object.entries(gearTypes).filter(([label])=>!fixedIds.has(label))
  .map(([label,type])=>[type,label]));
// Only importer aliases identify the same client type (see build_data/equipment.rs).
const typeAliases = new Map(Object.entries({TwoHandedSword:'Sword2H',TwoHandedMace:'Mace2H',
  TwoHandedAxe:'Axe2H',Totem:'OffHandTotem',DruidOffhand:'OffHandTotem'}));
function clientType(type) { return typeAliases.get(type) ?? type; }
// Distinct client types can share a display label, e.g. both crossbows.
for(const [alias,type] of Object.entries({Crossbow:'Crossbow2H',OffHandTotem:'DruidOffhand',
    FocusBookOffHand:'Focus',Sword_Phase_Blade:'Sword',Axe_Berserker_Axe:'Axe'})){
  weaponLabels.set(alias,weaponLabels.get(type));
}
for(const [alias,type] of typeAliases)weaponLabels.set(alias,weaponLabels.get(type));
function gemGroup(slot,type) {
  if(fixedIds.has(slot)){
    if(type!==gearTypes[slot])return null;
    return type==='Ring'||type==='Amulet'?'首饰':'防具';
  }
  // Shield sockets have no verified host effect in gear_sockets.rs.
  return type!=='Shield'&&weaponLabels.get(type)===slot?'武器':null;
}
function sourceItem(item) { return planItem(item,variant()); }
function planItem(item,v) {
  const gear=v.source?.gear;
  if(!gear || !item?.name)return null;
  if(weaponIds.includes(item.displaySlot) && gear[item.displaySlot]?.name===item.name)
    return gear[item.displaySlot];
  const id=fixedIds.get(item.slot);
  if(id!==undefined)return gear[id]?.name===item.name ? gear[id] : null;
  // read_build.js emits weapons in numeric slot order, skipping malformed mods.
  const candidates=weaponIds.map(key=>gear[key]).filter(g=>g?.name===item.name &&
    weaponLabels.get(g.itemType)===item.slot && (g.mods==null || Array.isArray(g.mods)));
  const rows=(v.gearAffixes||[]).filter(row=>row.slot===item.slot && row.name===item.name);
  if(!candidates.length || rows.length!==candidates.length)return null;
  return candidates[rows.indexOf(item)] ?? null;
}
function gearList(value) { return Array.isArray(value) ? value : []; }
function itemGrade(source,guide=build) {
  if (!source) return 'common';
  if (source.mythic || guide.gearEffects?.uniqueItem?.[source.key]?.isMythic) return 'mythic';
  if (source.type === 'uniqueItem') return 'unique';
  return ['magic','rare','legendary','set','unique','mythic'].includes(source.type) ? source.type : 'common';
}
function equipmentMark(item,v=variant(),guide=build) {
  const source = planItem(item,v), icon = source?.type==='uniqueItem' && artMeta.unique?.[source.key];
  const frame = node('span','','inventory');
  frame.dataset.grade = itemGrade(source,guide);
  frame.append(art('inventory-'+frame.dataset.grade,'inventory-back'));
  const image = art(icon ? 'uniqueItem-'+icon : 'item-'+gearTypes[item.slot],'equipment-mark');
  image.title = icon ? itemName(item,source) : item.slot+' · 部位图标';
  frame.append(image);
  return frame;
}
function socketEntries(item,v=variant(),guide=build) {
  const list=[];
  for(const s of gearList(planItem(item,v)?.sockets)){
    if(s?.type!=='rune'&&s?.type!=='gem')continue;
    const rune=s.type==='rune';
    const info=guide.gearSockets?.[rune?'runes':'gems']?.find(g=>g.key===s.key&&g.icon===s.icon);
    if(!info?.name)continue;
    const quality=info.quality?.toLowerCase()||['magic','rare','legendary'][info.rarity];
    const grade=Object.hasOwn(gradeNames,quality)?quality:'common';
    list.push({info:localized(s.type,s.key,info),rune,grade,icon:s.type+'-'+info.icon});
  }
  return list;
}
function targetBody(cls='card-body') {
  const body=node('div','',cls);
  body.dataset.heading=gameText?'HongHUD Build Target':'HongHUD 攻略目标';
  return body;
}
function socketCard(entry,item,pinned) {
  const {info,rune,grade,icon}=entry;
  const body=targetBody();
  const head=node('div','','item-head');
  const type=gameText?(rune?(info.type==='ConditionRune'?'Rune of Ritual':'Rune of Invocation'):'Gem'):
    rune?(info.type==='ConditionRune'?'仪式符文':'祈告符文'):'宝石';
  head.append(art(icon,'equipment-mark'),node('h3',info.name),node('div',(grade==='common'?'':gradeName(grade))+type,'item-type'),
    node('div',itemName(item,sourceItem(item)),'item-power'));
  body.append(head,node('div','','item-rule'));
  for(const effect of info.affixesDesc||[]){
    const line=node('div','','socket-effect');
    richLine(line,typeof effect==='string'?effect:effect.line);
    if(line.childNodes.length)body.append(line);
  }
  if(Number.isInteger(info.requireLv))body.append(node('div','需要等级: '+info.requireLv,'item-level'));
  detail.dataset.grade=grade;
  detail.dataset.pinned=String(pinned);
  detail.replaceChildren(body);
}
function wireGearTarget(target,index,inlay) {
  target.onpointerenter=e=>{
    if(e.pointerType==='mouse'&&wide.matches&&!(choices.gear>=0))renderDetail(index,inlay);
  };
  target.onpointerleave=()=>{
    if(category==='gear'&&wide.matches&&!(choices.gear>=0))renderDetail();
  };
  target.onclick=()=>{
    choices.gear=choices.gear===index&&choices.inlay===inlay?-1:index;
    choices.inlay=choices.gear<0?undefined:inlay;
    renderDetail();
  };
}
function readable(text) {
  return String(text||'').replace(/\{icon:bullet[^}]*\}/g,'• ').replace(/\{\/?(?:c(?:_\w+)?|u|b|i)\}/g,'').trim();
}
const gradeNames={common:'普通',magic:'魔法',rare:'稀有',legendary:'传奇',unique:'暗金',mythic:'神话暗金',set:'套装'};
function gradeName(grade) {
  return gameText?({common:'Common ',magic:'Magic ',rare:'Rare ',legendary:'Legendary ',
    unique:'Unique ',mythic:'Mythic Unique ',set:'Set '})[grade]:gradeNames[grade];
}
const numberText=n=>n.toLocaleString('zh-CN',{maximumFractionDigits:5});
function richLine(parent,text) {
  const clean=readable(text).replace(/\{(?:\/?c\w*|icon:[^}]+)\}/g,'');
  if(!clean||/[{}]/.test(clean))return;
  for(const part of clean.split(/(\[[\d,.]+\s*[-–]\s*[\d,.]+\]|\d[\d,.]*%?(?:\[x\])?)/g)){
    if(part)parent.append(node('span',part,part.startsWith('[')?'interval':/^\d/.test(part)?'gold':''));
  }
}
// Display source rolls verbatim. Quality must never be applied to the number again.
// Only reproduce colour combinations verified in the 74542 equipment captures.
function itemEnhancement(src,mods) {
  const selected=mods.filter(m=>m.critLevel!=null && m.critLevel!==0);
  const master=selected.length===1 && selected[0].critLevel===1 ? selected[0] : null;
  const bonus=mods.filter(m=>['X2_Transfiguration_AddQuality','X2_Transfiguration_AddQuality_Lesser'].includes(m.name));
  const quality=Number.isInteger(src.quality)&&src.quality>=0 ? src.quality : null;
  // 74542 attribute 435. The two transfiguration rolls have different
  // RandomInt ranges in AttributeFormulas. Never infer a bonus from a total.
  const cap=25;
  const extra=bonus.length===1 ? bonus[0] : null;
  const range=extra && artMeta.rolls?.[extra.name]?.ranges?.[0];
  const boosted=!!master && !!extra && master!==extra && !!range &&
    Number.isInteger(extra.value) && extra.value>=range[1] && extra.value<=range[2] &&
    quality===cap+extra.value;
  const standard=quality===cap && !bonus.length;
  return {master,quality,standard,boosted,ambiguous:selected.length>0&&!master};
}
function affixDisplay(state,mod,tempered) {
  if(!mod)return {icon:tempered?'temper':'bullet',tone:'roll'};
  const master=state.master===mod, greater=mod.greater===true;
  const changed=mod.name.startsWith('X2_Transfiguration_');
  const group=artMeta.temperGroups?.[mod.name];
  const icon=changed?'transfiguration':master?(greater?'enhanced':'masterwork'):
    greater?(tempered?'temper-greater':'greater'):tempered?(typeof group==='string'?'temper-'+group:'temper'):'bullet';
  const tone=state.boosted?(master?'roll-lilac':'roll-yellow'):
    state.standard&&!state.ambiguous?(master?'roll-master':'roll-quality'):'roll';
  return {icon,tone,master,greater,changed};
}
function cardSymbol(line,icon) {
  if(!icon)return;
  line.dataset.icon='card-'+icon;
  line.style.setProperty('--symbol','url("'+artUrl(line.dataset.icon)+'")');
}
function renderRoll(line,mod,entry,src,guide=build,tone="roll") {
  const tpl=readable(entry?.descTpl);
  // Parse only a single numeric placeholder, never evaluate imported code.
  const m=/([+x×]?)(?:\[\{value\d*\}(\s*\*\s*100)?(?:\|([~\d%x+.]+)\|)?\]|\{value\d*\})/i.exec(tpl);
  if(!m||/[{}]/.test(tpl.replace(m[0],''))){
    line.append(node('span',entry.label));
    return;
  }
  const percent=m[3]?.includes('%');
  const fmt=n=>numberText(n*(m[2]?100:1));
  const cached=artMeta.affixSource && guide.source?.catalogs?.affix===artMeta.affixSource && artMeta.rolls?.[mod.name];
  const ranges=entry.ranges??(cached?.tpl===entry.descTpl?cached.ranges:null);
  const tier=Array.isArray(ranges)&&ranges.filter(r=>Array.isArray(r)&&r.length===3&&r.every(Number.isFinite)
    &&r[0]<=src.itemPower&&r[1]<=r[2]).sort((a,b)=>b[0]-a[0])[0];
  const val=Number.isFinite(mod.value);
  const range=tier?'['+fmt(tier[1])+' - '+fmt(tier[2])+']':'';
  const value=val?fmt(mod.value):range;
  const prefix=m[1]||(m[3]?.includes('x')?'x':m[3]?.includes('~')&&mod.value>=0?'+':'');
  line.append(tpl.slice(0,m.index));
  if(val){
    const roll=node('span','','roll');
    if(prefix)roll.append(node('span',prefix,'roll-prefix'));
    roll.append(node('span',value+(percent?'%':''),tone==='roll'?'roll-neutral':tone));
    line.append(roll);
  }else if(value)line.append(node('span',prefix+value+(percent?'%':''),'interval'));
  const suffix=tpl.slice(m.index+m[0].length).trim();
  if(suffix)line.append(' '+suffix);
  if(val&&range&&tier[1]!==tier[2]){
    const outside=mod.value<tier[1]||mod.value>tier[2];
    const hint=node('span',' '+(outside?'基础 ':'')+range,'interval');
    hint.title='词缀基础范围';
    line.append(hint);
  }
}
function appendPrisms(line,name,makeArt=art) {
  const pool=prismPools.get(name.replace(/（回火）$/, '').replace(/[^\p{L}]/gu,''));
  if(!pool)return;
  const badges=node('span','','prism-icons');
  for(const prism of pool){
    const img=makeArt(prism.key,'prism-icon',prism.name);
    img.title=prism.name;
    badges.append(img);
  }
  line.append(badges);
}
function itemCard(item,pinned,guide=build,v=variant(),target=detail,makeArt=art) {
  const source=planItem(item,v),src=source||{},grade=itemGrade(source,guide);
  const displayName=itemName(item,source);
  const effects=guide.gearEffects||{};
  const unique=src.type==='uniqueItem'&&effects.uniqueItem?.[src.key];
  const base=unique?.name===item.name&&typeof src.itemType==='string'&&clientType(unique.equipType)===clientType(src.itemType)?unique:null;
  const body=targetBody();
  const hero=node('div','','item-head');
  const icon=src.type==='uniqueItem' && artMeta.unique?.[src.key];
  const image=makeArt(icon?'uniqueItem-'+icon:'item-'+gearTypes[item.slot],'equipment-mark');
  image.dataset.cell=gearTypes[item.slot]||'';
  image.alt=icon?displayName:item.slot+'部位图标';
  hero.append(image);
  const title=node('h3',displayName);
  const mods=gearList(src.mods).filter(mod=>typeof mod?.name==='string');
  const state=itemEnhancement(src,gearList(src.mods).filter(Boolean));
  const greater=mods.filter(m=>m?.greater===true);
  if(greater.length){
    const end=node('span',displayName.slice(-1),'star-end');
    end.append(makeArt('card-greater','greater-star',gameText?'Greater affix':'强效词缀'));
    title.replaceChildren(displayName.slice(0,-1),end);
  }
  const uniqueText=localized('uniqueItem',src.key,base);
  const place=uniqueText?.equipTypeName||slotName(item.slot).replace(/^戒指[一二]$/,'戒指');
  const ancestral=src.ancestral===true||greater.length>0;
  hero.append(title,node('div',(ancestral?(gameText?'Ancestral ':'先祖 '):'')+(source?gradeName(grade):'')+place,'item-type'));
  if(Number.isFinite(src.itemPower))hero.append(node('div',numberText(src.itemPower)+(gameText?' Item Power':' 物品强度'),'item-power'));
  if(state.quality!=null)hero.append(node('div',state.quality+(gameText?' Quality':' 品质'),'item-quality'));
  if(src.transfiguredAspect||mods.some(m=>m?.name?.startsWith('X2_Transfiguration_'))){
    const badge=node('div','','item-change');
    badge.append(makeArt('card-transfiguration','change-icon'),'已嬗变');
    hero.append(badge);
  }
  body.append(hero,node('div','','item-rule'));
  if(!src.itemType && Array.isArray(src.itemTypes)){
    const types=[...new Set(src.itemTypes.map(t=>t==='DaggerOffHand'?'匕首':weaponLabels.get(t)).filter(Boolean).map(slotName))];
    if(types.length)body.append(node('div',(gameText?'Type unspecified · ':'来源未指定类型 · ')+types.join(' / '),'item-base'));
  }else if(src.itemType===null)body.append(node('div',gameText?'Weapon type not set':'武器类型未配置','item-base'));
  const gemNames={Ruby:'红宝石',Topaz:'黄宝石',Sapphire:'蓝宝石',Emerald:'绿宝石',Amethyst:'紫宝石',Diamond:'钻石',Skull:'头骨宝石'};
  for(const [i,type] of gearList(src.gemTypes).entries()){
    const splinter=typeof type==='string' && /^splinter-of-[a-z-]{1,40}$/.test(type);
    if(!Object.hasOwn(gemNames,type)&&!splinter)continue;
    const label=splinter?type.replaceAll('-',' '):gameText?type:gemNames[type];
    body.append(node('div',gameText?'Socket '+(i+1)+' · '+label+' · Rank not set':
      '插孔 '+(i+1)+' · '+label+' · 等级未配置','item-base'));
  }
  for(const m of gearList(src.mods)){
    if(!m?.label||m.name||!Array.isArray(m.candidates))continue;
    if(m.tempered && m.labelKey){
      const label=localizedRoll({label:m.label},m.labelKey,'affix',true).label;
      body.append(node('div',label+(gameText?' · Temper tier unspecified':' · 回火等级未配置'),'item-base'));
      continue;
    }
    const labels=new Set(m.candidates.map(k=>localizedRoll({label:m.label},k).label));
    const label=labels.size===1?[...labels][0]:m.label;
    body.append(node('div',label+(gameText?' · Affix family only':' · 仅确认词缀族'),'item-base'));
  }
  for(const value of [uniqueText?.armor,uniqueText?.damage,...(uniqueText?.damageDetails||[]),...(uniqueText?.implict||[])]){
    if(typeof value==='string')body.append(node('div',readable(value),'item-base'));
  }
  const seen=new Set();
  function affix(name,mod,entry){
    entry=localizedRoll(entry,mod?.name);
    const display=entry?.label||name;
    const line=affixBox(name,guide,target!==detail),box=line.firstElementChild;
    line.dataset.stat=name;
    const text=node('span','','stat-copy');
    const tempered=entry?.tempered===true || name.endsWith('（回火）');
    const mark=affixDisplay(state,mod,tempered);
    cardSymbol(line,mark.icon);
    if(entry)renderRoll(text,mod,entry,src,guide,mark.tone);
    else text.textContent=name;
    line.replaceChildren(box,text);
    appendPrisms(line,name,makeArt);
    if(tempered)text.append(node('small',gameText?' Tempered':' 回火','temper-label'));
    const labels=[display,mark.greater&&(gameText?'Greater affix':'强效词缀'),
      mark.master&&(gameText?'Masterworked':'精造词缀'),mark.changed&&(gameText?'Transfigured':'嬗变')].filter(Boolean);
    line.title=labels.join(' · ')+(gameText?' · Select core affix':' · 点击标记核心词条');
    box.setAttribute('aria-label',(gameText?'Select core affix ':'标记核心词条 ')+display);
    body.append(line);
    seen.add(name);
  }
  for(const m of mods){
    const entry=guide.gearMods?.[m?.name];
    if(!entry?.label)continue;
    const label=entry.label+(entry.tempered?'（回火）':'');
    if(item.labels?.includes(label))affix(label,m,entry);
  }
  for(const name of item.labels||[])if(!seen.has(name))affix(name);
  if(item.unresolved){
    const unknown=mods.filter(m=>m?.name&&!guide.gearMods?.[m.name]?.label);
    for(const m of unknown)body.append(node('div',m.name+(Number.isFinite(m.value)?' · 原值 '+numberText(m.value):''),'unknown-roll'));
    body.append(node('small',item.unresolved+' 条词缀未匹配','interval'));
  }
  function power(value,kind=''){
    if(!value)return;
    const line=node('div','','item-affect '+kind);
    const symbol=kind==='changed'?'transfiguration':kind==='seal-line'?'':grade;
    if(['transfiguration','legendary','unique','mythic'].includes(symbol))cardSymbol(line,symbol);
    richLine(line,value);
    if(line.childNodes.length)body.append(line);
  }
  // The catalog also lists possible ordinary affixes. They are not author choices.
  for(const line of uniqueText?.affixesDesc||[]){
    if(typeof line==='string'&&/\{c_(unique|mythic|legendary|set)\}/.test(line))power(line);
  }
  const aspect=effects.aspect?.[src.key];
  if(src.type==='legendary'&&aspect?.name===item.name)power(localized('aspect',src.key,aspect).affixesDesc);
  const extra=effects.aspect?.[src.transfiguredAspect];
  if(src.transfiguredAspectName){
    const text=localized('aspect',src.transfiguredAspect,extra);
    power(text?.name||src.transfiguredAspectName,'changed');
    if(extra?.name===src.transfiguredAspectName)power(text.affixesDesc,'changed');
  }
  const seal=effects.horadric?.[src.horadric?.key];
  if(seal?.descTpl)power(seal.descTpl.replace(/\+?\{c_number\}\{h\d+\}\{\/c\}/g,'').replace(/\s+/g,' '),'seal-line');
  for(const {info,rune,icon} of socketEntries(item,v,guide)){
    const row=node('div','','socket'),copy=node('div','','socket-copy');
    row.append(makeArt(icon,'socket-art',info.name),copy);
    if(rune){
      copy.append(node('span',info.name+'　','rune-name'));
      richLine(copy,(info.affixesDesc||[]).map(x=>x.line).join(' '));
    }else{
      const group=gemGroup(item.slot,src.itemType);
      const english={武器:'Weapon:',首饰:'Jewelry:',防具:'Armor:'}[group];
      const effect=group && gearList(info.affixesDesc).find(t=>typeof t==='string'&&
        (t.startsWith(group)||gameText&&t.startsWith(english)));
      copy.textContent=effect?effect.replace(/^.*?[:：]\s*/,''):info.name;
    }
    row.title=info.name;
    body.append(row);
  }
  const lore=artMeta.itemLore?.[src.key]||artMeta.itemLore?.[base?.oldKey];
  const story=gameText?.uniqueItem?.[src.key]?.flavor || (lore?.name===item.name&&lore.flavor);
  if(story)body.append(node('div',readable(story),'item-lore'));
  if(Number.isInteger(src.requireLv))body.append(node('div','需要等级: '+src.requireLv,'item-level'));
  target.dataset.grade=grade;
  target.dataset.pinned=String(pinned);
  target.replaceChildren(body);
}
function placeItem(button,target=detail) {
  const a=button.getBoundingClientRect(),w=target.offsetWidth,h=target.offsetHeight;
  const x=a.right+10+w<=innerWidth-8?a.right+10:a.left-w-10;
  target.style.left=Math.max(8,Math.min(innerWidth-w-8,x))+'px';
  target.style.top=Math.max(8,Math.min(innerHeight-h-8,a.top+a.height/2-h*.37))+'px';
}
function affixBox(name,guide=build,preview=false,display=name) {
  const key = name.replace(/（回火）$/, '');
  const label = node('label','','core-affix'+(key===name?'':' temper'));
  const box = document.createElement('input');
  box.type = 'checkbox';
  box.checked = (guide.coreAffixes || []).includes(key);
  const bd = guide.bd, build_key = buildKey;
  if(preview)box.disabled=true;
  else
  box.onchange = () => send({core_affix:key,checked:box.checked,bd,build_key});
  label.append(box,document.createTextNode(display));
  return label;
}
// Keep the source order for comparison, sockets and OCR. Only the overview
// grid groups the Barbarian's two-handed weapons above main hand and offhand.
function placeWeapons(rows,entries) {
  const gear=variant().source?.gear;
  const hands=build.class==='Barbarian' && gear ? ['5','12','6','13'].map(id=>gear[id]) : [];
  const pending=[], used=new Set();
  rows.forEach((row,index)=>{
    if(row.className!=='piece weapon')return;
    const src=hands.length && sourceItem(entries[index]);
    const hand=src ? hands.indexOf(src) : -1;
    if(hand<0 || used.has(hand))pending.push(row);
    else {
      used.add(hand);
      row.dataset.hand=String(hand);
    }
  });
  // Legacy rows without a source must not displace a known slot.
  let hand=0;
  for(const row of pending){
    while(used.has(hand))hand++;
    row.dataset.hand=String(hand++);
  }
}
function gearCard(row,button,item,index) {
  const column = ['头盔','胸甲','手套','裤子'].includes(item.slot) ? 'armor' :
    ['靴子','护符','戒指一','戒指二'].includes(item.slot) ? 'jewel' : 'weapon';
  row.className = 'piece '+column;
  const mark = equipmentMark(item);
  row.dataset.grade = mark.dataset.grade;
  row.dataset.place = item.slot;
  const src=sourceItem(item);
  button.append(mark,node('span',slotName(item.slot),'slot-place'),node('span',itemName(item,src),'slot-name'));
  row.append(button);
  wireGearTarget(button,index);
  const entries=socketEntries(item);
  if(entries.length){
    const strip=node('div','','inlays');
    entries.forEach(({info,grade,icon},i)=>{
      const target=node('button','','inlay');
      target.dataset.grade=grade;
      const badge=node('span','','socket-badge');
      badge.append(art(icon,'inlay-icon'));
      target.append(badge,node('span',info.name,'inlay-name'));
      wireGearTarget(target,index,i);
      strip.append(target);
    });
    row.append(strip);
  }
  for (const name of item.labels||[]) {
    const translated=new Set();
    if(gameText)for(const mod of gearList(src?.mods)){
      const entry=build.gearMods?.[mod?.name];
      if(entry?.label && entry.label+(entry.tempered?'（回火）':'')===name){
        translated.add(localizedRoll(entry,mod.name).label+(entry.tempered?' (Tempered)':''));
      }
    }
    const line=affixBox(name,build,false,translated.size?[...translated].join(' / '):name);
    appendPrisms(line,name);
    row.append(line);
  }
  if (item.unresolved) row.append(node('small',item.unresolved+' 条待确认'));
}
// Slot zero is the seal. Preserve empty sockets and source order around it.
function talismanModel(v,guide) {
  const catalog=guide.charmCatalog,raw=v.source?.charms;
  const namedCharm=s=>s?.type==='Charm' && typeof s.name==='string' && !!s.name.trim();
  if(!Array.isArray(raw)||!raw.some(s=>s?.key||s?.type==='HoradricSeal'||namedCharm(s)))return null;
  const sets=new Map();
  function add(key,extra=false){
    const set=catalog?.itemSets?.[key];
    if(!set)return;
    if(!sets.has(key))sets.set(key,{...set,count:0,extra:0});
    sets.get(key)[extra?'extra':'count']++;
  }
  const slots=Array.from({length:7},(_,i)=>{
    const src=raw[i],kind=i?'charm':'seal';
    if(!i && !src?.key && src?.type==='HoradricSeal'){
      return {name:gameText?'Unspecified seal':'封印型号未知',src,
        grade:src.itemQuality==='Legendary'?'legendary':'common',affixes:catalog?.affixes?.seal||[]};
    }
    if(i && !src?.key && namedCharm(src)){
      const quality=String(src.itemQuality||'').toLowerCase();
      return {name:src.name,src,grade:Object.hasOwn(gradeNames,quality)?quality:'common',
        affixes:catalog?.affixes?.charm||[]};
    }
    if(!src?.key)return null;
    const info=localized('talisman',src.key,catalog?.[kind]?.find(x=>x.key===src.key&&x.icon===src.icon));
    if(!info)return {name:'未匹配的'+(i?'神符':'封印'),src,grade:'common'};
    const power=src.horadric?.key&&catalog.horadric?.find(x=>x.key===src.horadric.key);
    if(info.set)add(info.set);
    if(power?.kind==='setCount')add(power.setKey,true);
    const quality=src.key==='Talisman_Seal_Rare'?'rare':String(src.itemQuality||info.quality).toLowerCase();
    return {name:info.name,src,info,power,grade:Object.hasOwn(gradeNames,quality)?quality:'common',
      affixes:catalog.affixes?.[kind]||[]};
  });
  const extra=gearList(slots[0]?.src.mods).some(m=>m?.name==='Talisman_SealAffix_AdditionalCharmSlot')?1:0;
  const capacity=Math.min(6,(slots[0]?.info?.slots||6)+extra);
  return {slots,sets,capacity,reduction:slots[0]?.info?.key==='Talisman_Seal_MythicUnique_03'?1:0};
}
function talismanPanel(){
  const host=$('talisman');
  if(!host)return;
  host.replaceChildren();
  const model=category==='gear'&&talismanModel(variant(),build);
  host.hidden=!model;
  if(!model)return;
  const wheel=node('div','','relic-wheel');
  host.append(node('h3','护身符'),wheel);
  const offset=items('gear').length;
  model.slots.forEach((part,i)=>{
    const mark=node(part?'button':'span','',i?'relic-socket':'relic-seal');
    if(i){
      const rad=(i-1)*Math.PI/3;
      mark.style.left=(50+34.5*Math.sin(rad))+'%';
      mark.style.top=(50-34.5*Math.cos(rad))+'%';
      if(!part&&i>model.capacity)mark.classList.add('locked');
    }
    if(part){
      mark.setAttribute('aria-label',part.name);
      mark.dataset.slot=String(i);
      if(part.info)mark.append(art('talisman-'+part.info.icon,'relic-icon',part.name));
      else mark.textContent='?';
      wireGearTarget(mark,offset+i);
      mark.onfocus=()=>{if(mark.matches(':focus-visible')&&choices.gear<0)renderDetail(offset+i);};
      mark.onblur=()=>{if(category==='gear'&&choices.gear<0)renderDetail();};
    }
    wheel.append(mark);
  });
  for(const set of model.sets.values()){
    const max=Math.max(...set.bonuses.map(x=>x.required));
    host.append(node('div',set.name+'　'+(set.count+set.extra)+'/'+max,'relic-count'));
  }
}
function talismanCard(model,i,pinned){
  const {name,src,info,grade,affixes,power}=model.slots[i];
  const body=targetBody('card-body relic-body'),head=node('div','','item-head');
  detail.dataset.grade=grade;
  detail.dataset.pinned=String(pinned);
  detail.replaceChildren(body);
  if(info)head.append(art('talisman-'+info.icon,'equipment-mark',name));
  head.append(node('h3',name),node('div',gradeName(grade)+(gameText?(i?'Charm':'Seal'):(i?'神符':'封印')),'item-type'));
  if(Number.isFinite(src.itemPower))head.append(node('div',numberText(src.itemPower)+' 物品强度','item-power'));
  if(src.quality>0)head.append(node('div',src.quality+' 品质','item-quality'));
  body.append(head,node('div','','item-rule'));
  if(!info && !affixes){body.append(node('p',src.key));return;}
  for(const mod of Array.isArray(src.mods)?src.mods:[]){
    const def=localized('talismanAffix',mod?.name,affixes.find(x=>x.key===mod?.name));
    const line=node('div','','relic-roll');
    if(def?.descTpl){
      const tpl=def.descTpl.replaceAll('{br}',' ').replace(/\[\{VALUE\}\s*\*\s*10\s*\|1%\|\]/gi,
        ()=>Number.isFinite(mod.value)?numberText(mod.value*10)+'%':'—');
      renderRoll(line,mod,{label:readable(def.desc||tpl).replaceAll('{br}',' '),descTpl:tpl,
        ranges:(def.effectList||[]).map(r=>[r.ipower,r.min,r.max])},src);
    }
    else line.textContent='词缀未匹配';
    body.append(line);
  }
  if(!info){
    body.append(node('p',i ? (gameText?'Base item not uniquely identified':'同名神符，具体物品未确认') :
      (gameText?'Equipped charms · ':'已装备神符 · ')+model.slots.slice(1).filter(Boolean).length));
    return;
  }
  for(const text of [...(info.affixesDesc||[]),power?.descTpl].filter(Boolean)){
    const line=node('div','','item-affect');
    richLine(line,text);
    body.append(line);
  }
  if(!i&&info.slots)body.append(node('p','神符插槽　'+model.slots.slice(1).filter(Boolean).length+' / '+model.capacity));
  for(const [key,set] of model.sets){
    if(i&&info.set!==key&&power?.setKey!==key)continue;
    const count=set.count+set.extra;
    body.append(node('h4',set.name+'　'+count+'/'+Math.max(...set.bonuses.map(x=>x.required))));
    if(set.extra)body.append(node('small','装备 '+set.count+' 件 · 套装计数 +'+set.extra));
    if(model.reduction)body.append(node('small','钻石之心封印 · 需求减少 1 件，最低 2 件'));
    for(const bonus of set.bonuses){
      const required=Math.max(2,bonus.required-model.reduction);
      const active=count>=required;
      const line=node('div','',active?'relic-bonus live':'relic-bonus');
      line.append(node('strong',bonus.required+' 件效果'+(required!==bonus.required?'（需 '+required+' 件）':'')+' · '+(active?'已激活':'未激活')));
      for(const text of bonus.affixesDesc||[]){
        const p=node('div','');richLine(p,text);line.append(p);
      }
      body.append(line);
    }
  }
  if(info.levelRequirement)body.append(node('div','需要等级: '+info.levelRequirement,'item-level'));
}
function emblem() {
  const badge = node('div','','emblem');
  badge.append(seal(build.class),node('h3',classes[build.class]||build.class),node('p','选择装备查看详情'));
  const bar = node('div','','loadout');
  const equipped = variant().source?.equipSkills;
  const skills = [...skillBook.values()];
  if(Array.isArray(equipped)&&equipped.some(Boolean)){
    for(const [i,key] of ['1','2','3','4','L','R'].entries()){
      const skill=equipped[i];
      const base=skillText(skill&&skills.find(s=>s.key&&s.key===skill.key)||skill&&skills.find(s=>s.icon&&s.icon===skill.icon));
      const frame=node('div','','loadout-frame');
      if(base){
        const icon='skill-'+(skill.icon||base.icon);
        frame.tabIndex=0;
        frame.append(art(icon,'loadout-icon',base.name));
        hoverCard(frame,base.name,skill.rank?'等级 '+skill.rank:'主动技能',skillDescription(base,skill.rank||1),icon);
      }
      frame.append(node('kbd',key));
      bar.append(frame);
    }
    badge.append(bar);
  }
  return badge;
}
function drawer(open) {
  $('shelf').dataset.open = String(open);
  $('scrim').hidden = !open;
  $('shelf-toggle').setAttribute('aria-expanded',String(open));
  if (open) $('guide-search').focus();
}
function guideCommand(card, action) {
  const cmd = {guide:card.id, action, build_key:buildKey ?? 0};
  if (action==='star') cmd.on = !card.starred;
  send(cmd);
}
function splitTitle(title) {
  const prefix = title.match(/^【([^】]{1,24})】\s*(?=\S)/);
  return {heading:prefix ? title.slice(prefix[0].length) : title, credit:prefix?.[1]};
}
// The host revalidates a stored guide before showing it. Mark the row until
// the shelf comes back so the click is not silent.
function opening(card) {
  openingId = card.id;
  drawer(false);
  setGuidance('正在打开「' + (card.title || card.id) + '」…');
  drawShelf();
}
const updates=new Set();
function updateBadge(id,changed){
  if(changed)updates.add(id);else updates.delete(id);
  drawShelf();
}
function guideTools(title){
  const modal=$('guide-tools'),body=$('tools-content');
  $('tools-title').textContent=title;
  body.replaceChildren();
  if(!modal.open)modal.showModal();
  return body;
}
$('tools-close').onclick=()=>$('guide-tools').close();
function historyList(id,rows){
  const body=guideTools('历史版本 · '+id);
  body.append(node('p',rows.length?'选择版本查看差异，恢复前会保留当前版本。':'暂无历史版本。更新后最多保留最近 10 版。'));
  for(const row of rows){
    const button=action('',()=>{
      $('guide-tools').close();
      send({guide:id,action:'version',stamp:row.stamp});
    },'version-row');
    button.append(node('b',planName(row.name,row.variant)),node('small',new Date(row.stamp).toLocaleString('zh-CN')+' 归档 · 修订 '+(row.revision||'未知')));
    body.append(button);
  }
}
$('versions').onclick=()=>send({guide:build.bd,action:'history'});
function removedGuide(id){
  const toast=$('import-toast');
  toast.replaceChildren('已移除 '+id,action('撤销',()=>{
    toast.hidden=true;
    send({guide:id,action:'undo'});
  },'quiet'));
  toast.hidden=false;
  clearTimeout(toastTimer);
  toastTimer=setTimeout(()=>toast.hidden=true,10000);
}
function guideMenu(c){
  const body=guideTools(c.title||c.id);
  const link=c.url||'https://www.d2core.com/d4/planner?bd='+c.id;
  const input=node('input','');
  input.maxLength=160;input.placeholder='添加本机备注';input.value=c.note||'';
  input.setAttribute('aria-label','攻略备注');
  const close=()=>$('guide-tools').close();
  const run=(action,extra={})=>{close();send({guide:c.id,action,...extra});};
  function copy(value){
    const field=node('input','');
    field.value=value;field.readOnly=true;body.append(field);field.select();
    if(document.execCommand('copy')){close();importDone('已复制到剪贴板');}
    else field.title='按 Ctrl + C 复制';
  }
  body.append(node('p',(c.platform||c.id)+' · '+planName(c.name,c.variant)),input,
    action('保存备注',()=>run('note',{text:input.value.trim()}),'primary'),
    action('检查更新',()=>{close();beginGuide();readGuide(c.url||c.id,true);},'secondary'),
    action('历史版本',()=>run('history'),'secondary'),
    action('打开原始页面 ↗',()=>run('source'),'secondary'),
    action('复制攻略链接',()=>copy(link),'secondary'));
  if(!c.url)body.append(action('复制编号',()=>copy(c.id),'secondary'));
}
function guideFields(b,v){
  const sections={装备:new Map(),技能树:new Map(),巅峰盘:new Map(),佣兵:new Map(),战争计划:new Map()};
  const put=(group,key,title,value)=>sections[group].set(key,{title,value:String(value)});
  const src=v.source||{};
  for(const [id,g] of Object.entries(src.gear||{})){
    if(!g?.name)continue;
    const slot=fixedSlots[id]||weaponLabels.get(g.itemType)||('武器 '+id);
    put('装备',id,slot,g.name);
    put('装备',id+'/quality',slot+' · 品质',[gradeNames[itemGrade(g,b)],g.itemPower&&'强度 '+g.itemPower,g.quality!=null&&'品质 '+g.quality,g.transfiguredAspectName].filter(Boolean).join(' · '));
    const state=itemEnhancement(g,gearList(g.mods).filter(Boolean));
    for(const [i,m] of gearList(g.mods).entries()){
      if(!m)continue;
      const def=b.gearMods?.[m.name],tpl=def?.descTpl||'';
      const value=m.value==null?'':numberText(m.value*(/\*\s*100/.test(tpl)?100:1))+(/%/.test(tpl)?'%':'');
      put('装备',id+'/mod'+i,slot+' · 词缀 '+(i+1),[m.greater===true&&'★',def?.label||m.name,value,state.master===m&&'精造'].filter(Boolean).join(' '));
    }
    for(const [i,s] of gearList(g.sockets).entries()){
      if(s)put('装备',id+'/socket'+i,slot+' · 插槽 '+(i+1),b.gearSockets?.[s.type==='rune'?'runes':'gems']?.find(x=>x.key===s.key)?.name||s.key);
    }
  }
  for(const [i,c] of Object.entries(src.charms||{})){
    if(!c?.key && !(c?.type==='Charm' && typeof c.name==='string'))continue;
    const def=[...b.charmCatalog?.charm||[],...b.charmCatalog?.seal||[]].find(x=>x.key===c.key);
    put('装备','charm'+i,'护身符 · '+(+i+1),[def?.name||c.key||c.name,...gearList(c.mods).map(m=>m?.name&&[(b.gearMods?.[m.name]?.label||m.name),m.value].join(' '))].filter(Boolean).join(' · '));
  }
  for(const [i,key] of Object.entries(src.expertise||{})){
    const match=b.classCatalog?.expertise?.find?.(x=>x.key===key);
    put('技能树','expertise'+i,'职业特性',match?.name||JSON.stringify(key));
  }
  if(!Object.keys(src.gear||{}).length)for(const item of v.gearAffixes||[])put('装备',item.slot,item.slot,[item.name,...item.labels||[]].join(' · '));
  for(const n of v.nodes||[])put('技能树',n.id,n.name||'节点 '+n.id,n.points+' 点');
  for(const [i,s] of (src.equipSkills||[]).entries()){
    if(!s?.key)continue;
    const skill=[...skillBook.values()].find(x=>x.key===s.key);
    put('技能树','slot'+i,'技能栏 '+(i+1),[skill?.name||s.key,s.rank&&'等级 '+s.rank,s.arsenal].filter(Boolean).join(' · '));
  }
  for(const [i,p] of (v.paragon||[]).entries()){
    const title=b.paragonBoards?.[p.id]?.name||p.id;
    put('巅峰盘',p.id,title,['第 '+(i+1)+' 盘','旋转 '+p.rotation+' 次',...boardLinks(p).flatMap(l=>[l.parent,l.direction.join(',')]),...(p.glyphs||[]).map(x=>x.name+' '+x.rank+' 级')].filter(Boolean).join(' · '));
    for(const cell of p.selected||[])put('巅峰盘',p.id+'/'+cell,title+' ('+cell.join(',')+')','已点亮');
  }
  const m=src.mercenary||{},cat=b.mercenaryCatalog||artMeta.mercenaryCatalog||{};
  const names=new Map([...(cat.members||[]),...(cat.members||[]).flatMap(x=>x.nodes||[])].map(x=>[x.key,x.name]));
  for(const [k,label] of Object.entries({primary:'雇佣',reinforcement:'援兵',skill:'援兵技能',opportunity:'触发条件'})){
    if(m[k])put('佣兵',k,label,names.get(m[k])||m[k]);
  }
  for(const [key,val] of Object.entries(m.spentMap||{}))put('佣兵',key,names.get(key)||key,val);
  for(const [key,plan] of Object.entries(src.warplan||{})){
    const branch=b.warplanCatalog?.find(x=>x.key===key);
    for(const [id,val] of Object.entries(plan||{})){
      const name=branch?.nodes?.find(x=>String(x.id)===id)?.name;
      put('战争计划',key+'/'+id,(branch?.name||key)+' · '+(name||id),val+' 点');
    }
  }
  return sections;
}
function guideDiff(old,from,b,to){
  const a=guideFields(old,old.variants[from]),z=guideFields(b,b.variants[to]);
  return Object.entries(a).map(([title,items])=>{
    const next=z[title],changes=[];
    for(const k of new Set([...items.keys(),...next.keys()])){
      const before=items.get(k),after=next.get(k);
      if(before?.value!==after?.value||before?.title!==after?.title)
        changes.push([after?.title||before.title,before?.value??'未配置',after?.value??'未配置']);
    }
    return {title,changes};
  });
}
function renderDiff(){
  const {previous,from,b,restore,refresh}=offeredGuide,box=$('diff-box');
  box.hidden=!previous||!refresh;
  box.replaceChildren();
  if(box.hidden)return;
  const left=node('select',''),right=node('select','');
  for(const [select,guide,i,label] of [[left,previous,from,'本机方案'],[right,b,chosenPlan,'目标方案']]){
    select.setAttribute('aria-label',label);
    select.append(...guide.variants.map((v,j)=>new Option((guide===b&&offeredGuide.changed.has(j)?'●  ':'')+planName(v.name,j),j)));
    if(i==null)select.prepend(new Option('请选择目标方案',''));
    select.value=i??'';
  }
  left.onchange=()=>{offeredGuide.from=Number(left.value);renderDiff();};
  right.onchange=()=>{
    const i=right.value===''?null:Number(right.value);
    if(i!=null&&offeredGuide.matches[i]>=0)offeredGuide.from=offeredGuide.matches[i];
    selectOffer(i);
  };
  const top=node('div','','diff-top');
  top.append(left,node('b','→'),right);
  box.append(node('small','本机修订 '+(previous.source?.revision||'未知')+'　→　'+(restore?'历史':'线上')+'修订 '+(b.source?.revision||'未知')),top);
  if(offeredGuide.changed.size)box.append(node('small','● 变动或待匹配方案　'+[...offeredGuide.changed].map(n=>'第 '+(n+1)+' 套').join('、')));
  if(chosenPlan!=null&&offeredGuide.matches[chosenPlan]!==from)box.append(node('p','两侧方案未自动匹配，请核对名称与序号。'));
  const oldNames=previous.variants.map(v=>v.name),newNames=b.variants.map(v=>v.name);
  const added=newNames.filter(x=>!oldNames.includes(x)),removed=oldNames.filter(x=>!newNames.includes(x));
  if(added.length||removed.length)box.append(node('p',[added.length&&'新增或改名 '+added.join('、'),removed.length&&'移除或改名 '+removed.join('、')].filter(Boolean).join('　')));
  if(chosenPlan==null)return;
  const groups=guideDiff(previous,from,b,chosenPlan);
  const list=node('div','','diff-list');
  let expanded=false;
  for(const {title,changes} of groups){
    const group=node('details','');
    group.append(node('summary',title+'　'+(changes.length?changes.length+' 处变化':'未发现变化')));
    for(const [name,before,after] of changes){
      const row=node('div','','diff-row');
      row.append(node('b',name),node('span',before),node('i','→'),node('span',after));
      group.append(row);
    }
    if(changes.length&&!expanded)group.open=expanded=true;
    list.append(group);
  }
  box.append(list);
  if(!expanded)box.append(node('small','当前方案的对比项相同，其他方案、目录或来源信息可能有变化。'));
}
let cancelShelfDrag;
function startShelfDrag(e,row,card) {
  if(e.button!==0 || !e.isPrimary || e.target.closest('.shelf-action,.guide-more') || openingId)return;
  cancelShelfDrag?.();
  const list=$('guide-list'), rect=row.getBoundingClientRect();
  const rows=Array.from(list.querySelectorAll('.shelf-row'));
  const groups=[true,false].map(on=>rows.filter(r=>r.dataset.starred===String(on)));
  let ghost,marker,zone,frame,drop,point=e;
  function start(){
    row.setPointerCapture(e.pointerId);
    ghost=row.cloneNode(true);
    ghost.classList.add('shelf-ghost');
    ghost.inert=true;
    ghost.style.width=rect.width+'px';
    marker=node('div','','shelf-marker');
    document.body.append(ghost,marker);
    row.classList.add('shelf-moving');
    if(!groups[0].length || !groups[1].length){
      zone=node('div',groups[0].length?'拖到这里取消收藏':'★ 拖到这里收藏','shelf-drop');
      if(groups[0].length)list.append(zone);
      else list.prepend(zone);
    }
  }
  function locate(){
    const {clientX:x,clientY:y}=point, box=list.getBoundingClientRect();
    ghost.style.left=rect.left+x-e.clientX+'px';
    ghost.style.top=rect.top+y-e.clientY+'px';
    marker.hidden=true;
    drop=null;
    zone?.classList.remove('over');
    if(x<box.left || x>box.right || y<box.top || y>box.bottom)return;
    const divider=list.querySelector('.shelf-divider')?.getBoundingClientRect();
    const on=divider?y<(divider.top+divider.bottom)/2:
      !groups[0].length?y<zone.getBoundingClientRect().bottom:
      !zone || y<zone.getBoundingClientRect().top;
    const targets=groups[on?0:1];
    if(!targets.length){
      zone.classList.add('over');
      drop={on,anchor:null,after:false};
      return;
    }
    // Use a neighbor ID, never a filtered index in the persisted list.
    const target=targets.find(r=>y<=r.getBoundingClientRect().bottom) || targets.at(-1);
    if(target===row)return;
    const bounds=target.getBoundingClientRect(), after=y>(bounds.top+bounds.bottom)/2;
    drop={on,anchor:target.dataset.id,after};
    marker.style.left=bounds.left+'px';
    marker.style.width=bounds.width+'px';
    marker.style.top=Math.max(box.top,Math.min(box.bottom-2,after?bounds.bottom:bounds.top))+'px';
    marker.hidden=false;
  }
  function scroll(){
    const box=list.getBoundingClientRect(), {clientX:x,clientY:y}=point;
    if(x>=box.left && x<=box.right && y>=box.top && y<=box.bottom){
      const prev=list.scrollTop;
      list.scrollTop+=y<box.top+24?-7:y>box.bottom-24?7:0;
      if(prev!==list.scrollTop)locate();
    }
    frame=requestAnimationFrame(scroll);
  }
  function move(event){
    if(event.pointerId!==e.pointerId)return;
    if(!ghost){
      if(Math.hypot(event.clientX-e.clientX,event.clientY-e.clientY)<6)return;
      start();
      scroll();
    }
    point=event;
    locate();
  }
  function finish(event){
    if(event.pointerId!==e.pointerId)return;
    if(ghost){point=event;locate();}
    cancel();
    if(drop)send({guide:card.id,action:'move',build_key:buildKey??0,...drop});
  }
  function key(event){if(event.key==='Escape')cancel();}
  function cancel(){
    cancelShelfDrag=null;
    window.removeEventListener('pointermove',move);
    window.removeEventListener('pointerup',finish);
    window.removeEventListener('pointercancel',cancel);
    window.removeEventListener('blur',cancel);
    window.removeEventListener('keydown',key);
    if(!ghost)return;
    cancelAnimationFrame(frame);
    ghost.remove();marker.remove();zone?.remove();
    row.classList.remove('shelf-moving');
    // Keep capture through pointerup even after Escape so the button won't receive a click.
  }
  cancelShelfDrag=cancel;
  window.addEventListener('pointermove',move);
  window.addEventListener('pointerup',finish);
  window.addEventListener('pointercancel',cancel);
  window.addEventListener('blur',cancel);
  window.addEventListener('keydown',key);
}
function drawShelf() {
  cancelShelfDrag?.();
  const klass = $('guide-class').value;
  const query = $('guide-search').value.trim().toLowerCase();
  const list = $('guide-list');
  const season=$('guide-season').value;
  const shown = cards.filter(c=>(!season||String(c.season)===season)&&(!klass || c.class===klass) && (!onlyStars || c.starred) &&
    [c.title,c.note,c.id,c.name,c.url,c.platform,c.season && 'S'+c.season,classes[c.class],c.class].some(v=>String(v||'').toLowerCase().includes(query)));
  $('shelf-count').textContent = shown.length;
  $('shelf-empty').hidden = Boolean(shown.length);
  $('empty-shelf-text').textContent = !cards.length ? '导入后自动保存到本机' :
    onlyStars && !cards.some(c=>c.starred) ? '点击星标，收藏常用攻略' : '没有匹配的攻略';
  $('clear-filters').hidden = !cards.length;
  $('only-stars').setAttribute('aria-pressed',String(onlyStars));
  $('manage').setAttribute('aria-pressed',String(managing));
  $('manage').textContent = managing ? '完成' : '管理';
  $('manage').disabled = !cards.some(c=>c.id!==build?.bd);
  const rows = [];
  for (const starred of [true,false]) {
    const group = shown.filter(c=>Boolean(c.starred)===starred);
    if (!group.length) continue;
    if(!starred && rows.length)rows.push(node('div','','shelf-divider'));
    for (const c of group) {
      const active = c.id === build?.bd;
      const row = node('div','','shelf-row');
      row.dataset.id=c.id;
      row.dataset.starred=String(starred);
      row.onpointerdown=e=>startShelfDrag(e,row,c);
      row.ondragstart=e=>e.preventDefault();
      const open = node('button','','guide-open');
      const title = c.title || c.id;
      const label = classes[c.class] || c.class || '未知职业';
      row.dataset.active = String(active);
      row.dataset.pending = String(c.id === openingId);
      open.title = title+' · '+(c.platform||c.id)+' · '+planName(c.name||'',c.variant);
      if (active) open.setAttribute('aria-current','true');
      const info = node('span','','guide-info');
      const {heading,credit} = splitTitle(title);
      const meta = [label,c.season&&'S'+c.season,credit,c.platform||c.id,!c.complete&&'部分'];
      open.setAttribute('aria-label',open.title);
      info.append(node('b',heading),node('small',meta.filter(Boolean).join(' · ')));
      const status=[active&&'使用中',updates.has(c.id)&&'有更新',c.note].filter(Boolean).join(' · ');
      if(status)info.append(node('small',status,'guide-status'));
      tint(open,c.class);
      open.append(seal(c.class),info);
      open.onclick = ()=>{
        if (!active) { opening(c); guideCommand(c,'open'); }
        else { drawer(false); $('reading').scrollTop = 0; }
      };
      const remove = managing && !active;
      const action = node('button',remove?'×':c.starred?'★':'☆','shelf-action');
      action.title = remove ? '移除本机副本' : c.starred ? '取消收藏' : '收藏攻略';
      action.setAttribute('aria-label',action.title+' '+title);
      if (!remove) action.setAttribute('aria-pressed',String(c.starred));
      action.onclick = ()=>{
        if (!remove) return guideCommand(c,'star');
        $('forget-description').textContent = title+' · '+c.id;
        $('confirm-forget').onclick = ()=>guideCommand(c,'forget');
        $('forget-guide').showModal();
      };
      const more=node('button','⋯','guide-more');
      more.setAttribute('aria-label','攻略操作 '+c.id);
      more.onclick=()=>guideMenu(c);
      row.oncontextmenu=e=>{e.preventDefault();guideMenu(c);};
      row.append(open,action,more);
      rows.push(row);
    }
  }
  list.replaceChildren(...rows);
  if (openingId) rows.find(r => r.dataset.pending === 'true')?.firstElementChild.focus();
  const current = cards.find(c=>c.id===build?.bd);
  const star = $('star-current');
  star.hidden = !current;
  if (current) {
    star.textContent = current.starred ? '★ 已收藏' : '☆ 收藏';
    star.setAttribute('aria-pressed',String(current.starred));
    star.onclick = ()=>guideCommand(current,'star');
  }
}
function setShelf(entries,error) {
  if (openingId) { if (error) drawer(true); openingId = null; if (build) updateGuidance(); else setGuidance(''); }
  cards = entries;
  const season=$('guide-season'),last=season.value;
  const seasons=[...new Set(cards.map(c=>c.season).filter(Boolean).map(String))].sort((a,b)=>b-a);
  season.replaceChildren(new Option('全部赛季',''),...seasons.map(n=>new Option('S'+n,n)));
  if(seasons.includes(last))season.value=last;
  if (!cards.some(c=>c.id!==build?.bd)) managing = false;
  const select = $('guide-class'), previous = select.value;
  const keys = [...new Set(cards.map(c=>c.class).filter(Boolean))];
  select.replaceChildren(new Option('全部职业',''),...keys.map(k=>new Option(classes[k] || k,k)));
  if (keys.includes(previous)) select.value = previous;
  $('shelf-error').textContent = error || '';
  $('shelf-error').hidden = !error;
  drawShelf();
}
$('guide-search').oninput = $('guide-class').onchange = $('guide-season').onchange = drawShelf;
$('only-stars').onclick = ()=>{onlyStars = !onlyStars; drawShelf();};
$('manage').onclick = ()=>{managing = !managing; drawShelf();};
$('clear-filters').onclick = ()=>{
  onlyStars = false;
  $('guide-season').value = $('guide-class').value = $('guide-search').value = '';
  drawShelf();
};
$('shelf-toggle').onclick = ()=>drawer(true);
$('shelf-close').onclick = $('scrim').onclick = ()=>drawer(false);
$('shelf').onkeydown = e=>{if (e.key==='Escape') {drawer(false);$('shelf-toggle').focus();}};


function setEngine(tone, label) {
  $('state').dataset.tone = tone;
  if ($('engine').textContent !== label) $('engine').textContent = label;
}
// The status bar carries the next step next to the engine state. A sentence
// that only repeats the state label adds nothing, so it stays hidden.
function setGuidance(text) {
  const next = text && text !== $('engine').textContent ? text : '';
  $('byline').textContent = next;
  $('byline').hidden = !next;
}
function updateGuidance() {
  if (!build) return;
  const item = items(category)[choices[category]];
  let next = guidanceStatus;
  if (!next && !item && !items(category).length) next = emptyText(category);
  if (!next && category==='boards' && variant().paragonPartial) next = partialBoardText();
  if (!next && !item) next = '在游戏中打开对应面板，助手会自动识别。';
  if (!next && category === 'gear') next = '切回游戏，悬停' + item.slot + '，对照装备卡上的青色词条长条。';
  if (!next && category === 'skills') {
    next = '切回游戏，打开技能树，将「' + item.name + '」移入视野，' +
      (item.kind === 'skill' ? '核对金框标注的攻略点数。' : '核对对应分支的高亮轮廓。');
  }
  if (!next && category === 'boards') next = '切回游戏，打开巅峰盘并移到「' + boardName(item.id) + '」，核对节点、雕文和接门。';
  if (!next && category === 'warplan') next = '游戏左侧活动路线会变化。按右侧分支核对攻略，手柄移动后请露出多个节点。';
  setGuidance(next);
}
function connecting() {
  guidanceStatus = '配装已载入，正在连接识别引擎…';
  $('recover').hidden = true;
  $('visibility').textContent = '高亮状态待确认';
  $('highlight').dataset.on = 'false';
  $('last-match').textContent = '等待首次游戏内识别';
  $('history').hidden = true;
  setEngine('neutral','正在连接识别引擎…');
  updateGuidance();
}
function runtime(s) {
  if (!build) return;
  if (build.variants[s.variant] && variantIndex !== s.variant) selected(s.variant);
  $('recover').hidden = true;
  const unavailable = !s.visible && s.visibility_requested === true;
  $('visibility').textContent = s.visible ? '高亮已开启' : unavailable ? '高亮暂不可用' : '高亮已隐藏';
  $('highlight').dataset.on = String(s.visible === true);
  $('last-match').textContent = states[s.last_match]?.[1] || '等待首次游戏内识别';
  let [tone, label] = states[s.state] || ['neutral','等待识别游戏画面'];
  if (s.state === stateId.ClassMismatch) {
    tone = 'error';
    label = '职业不符 · 当前' + (classes[s.game_class] || '角色') + ' / 配装' + (classes[build.class] || build.class);
  } else if (unavailable) {
    label = '当前方案没有可用指引，请切换方案';
  } else if (!s.visible && s.state === stateId.Idle) {
    label = '识别已暂停 · 按 F9 恢复';
  }
  if (!unavailable && s.state === stateId.WaitingGame && s.last_problem) label += ' · 刚才在游戏中：' + s.last_problem;
  if (s.error || (s.state !== stateId.WaitingGame && s.visible && s.affix_issue)) {
    tone = 'error';
    label = s.error || s.affix_issue;
  }
  guidanceStatus = tone === 'error' || unavailable ? label : !s.visible ? '高亮已隐藏，按 F9 恢复。' : '';
  if (s.state === stateId.WaitingParagonClass) guidanceStatus = label;
  // The footer only adds the previous match when it says something new.
  $('history').hidden = !states[s.last_match] || states[s.last_match][1] === label;
  setEngine(tone,label);
  updateGuidance();
}
function stopped(reason) {
  guidanceStatus = '识别引擎已停止。点击「重新启动」恢复游戏内高亮。';
  $('visibility').textContent = '高亮不可用';
  $('highlight').dataset.on = 'false';
  setEngine('error',reason);
  $('recover').hidden = !build;
  updateGuidance();
}
const importDialog=$('import-dialog');
const importHint='点击平台名在浏览器中查找攻略，复制链接后回到这里按 Ctrl + V。';
$('guide-sites').onclick=e=>{
  const link=e.target.closest('a[href]');
  if(!link)return;
  e.preventDefault();
  send({guideSite:link.href});
};
let offeredGuide=null, chosenPlan=null, onlineRead=false, toastTimer;
const offerCard=node('aside','','gear-detail preview-item');
function editor(open,focus=false){
  $('replace').setAttribute('aria-expanded',String(open));
  if(open){
    drawer(false);
    if(!importDialog.open)importDialog.showModal?.();
    if(focus)$('entry').focus();
  }else{
    importDialog.close?.();
    $('offer').hidden=true;
    $('importer').hidden=false;
    $('diff-box').hidden=true;
    $('import-title').textContent='导入攻略';
    $('offer-options').replaceChildren();
    $('paste-list').hidden=true;
    offerCard.remove();
    popover.remove();
    offeredGuide=null;
    offerTicket=null;
    if(focus)$('replace').focus();
  }
}
function feedback(text,busy,error=false){
  $('form').setAttribute('aria-busy',String(busy));
  $('form').dataset.result=error?'error':'';
  $('go').disabled=$('paste-guide').disabled=$('entry').readOnly=busy;
  $('go').textContent=busy?'读取中…':error?'重试':'读取攻略';
  $('abort-guide').textContent=busy?'取消读取':'取消';
  $('entry').setAttribute('aria-invalid',String(error));
  $('variants').disabled=$('refresh').disabled=$('restore').disabled=$('replace').disabled=busy;
  $('feedback').textContent=text;
  if(error||busy){
    $('offer').hidden=true;
    $('importer').hidden=false;
    editor(true);
  }
}
function importDone(note){
  feedback(importHint,false);
  editor(false,true);
  const toast=$('import-toast');
  toast.textContent=note;
  toast.hidden=false;
  clearTimeout(toastTimer);
  toastTimer=setTimeout(()=>toast.hidden=true,3500);
}
function dismissOffer(){
  $('import-title').textContent='导入攻略';
  offerTicket=null;
  offeredGuide=null;
  $('offer').hidden=true;
  $('importer').hidden=false;
  $('offer-options').replaceChildren();
  offerCard.remove();
  popover.remove();
  feedback(importHint,false);
  editor(true,true);
}
function cancelGuide(){
  send({cancel_import:true});
  feedback(importHint,false);
  editor(false,true);
}
$('abort-guide').onclick=$('cancel-import').onclick=cancelGuide;
importDialog.oncancel=e=>{e.preventDefault();cancelGuide();};
function parseGuideText(raw){
  const text=raw.trim().replace(/[\u200b\ufeff]/g,'');
  const found=new Map();
  function add(id,n){
    const url='https://www.d2core.com/d4/planner?bd='+id+(n?'&var='+n:'');
    found.set(url,{id,n,input:n?url:id});
  }
  if(/^[\w-]{1,32}$/.test(text))add(text);
  const cleaned=text.replace(/\s*([?=&])\s*/g,'$1').replace(/&amp;/g,'&');
  for(const [url] of cleaned.matchAll(/https?:\/\/[^\s<>"'，。！？、【】（）\u4e00-\u9fff]+/gi)){
    let u;
    try{u=new URL(url.replace(/[.,;!)}\]]+$/,''));}catch{continue;}
    if(u.protocol==='https:'&&!u.port&&!u.username&&!u.password&&u.href.length<=2048){
      const host=u.hostname.replace(/^www\./,'');
      const page=host+u.pathname;
      if(/^(maxroll\.gg\/d4\/(?:planner|build-guides)\/[\w-]+|d4builds\.gg\/builds\/[\w-]+|mobalytics\.gg\/diablo-4\/(?:(?:profile\/[\w-]+\/|planner\/)?builds|guides)\/[\w-]+|infinitybuilds\.gg\/[\w-]{1,5}\/(?:builds|guides)\/[\w-]+)\/?$/.test(page)){
        const label=host+' · '+u.pathname.split('/').filter(Boolean).pop();
        const selector=u.searchParams.get('var')??u.searchParams.get('variant')??u.hash;
        found.set(u.href,{id:label+(selector?' · '+selector:''),input:u.href});
        continue;
      }
    }
    if(!['www.d2core.com','d2core.com'].includes(u.hostname)||u.username||u.password||u.port||!/^\/d4\/planner\/?$/.test(u.pathname))continue;
    const id=u.searchParams.get('bd'), n=u.searchParams.get('var');
    if(!id||!/^[\w-]{1,32}$/.test(id))continue;
    if(n!==null&&(!/^[1-9]\d*$/.test(n)||!Number.isSafeInteger(+n)))continue;
    add(id,n);
  }
  if(!found.size&&!/https?:/i.test(text)){
    for(const [,id] of text.matchAll(/(?:暗黑核(?:攻略|配装)?(?:编号|ID)?|攻略编号|配装编号)\s*[:：#]?\s*([\w-]{1,32})(?![\w-])/gi))add(id);
  }
  return [...found.values()];
}
function articleLinks(links,articleUrl){
  feedback(importHint,false);
  pasteGuide(links.join('\n'),true,articleUrl);
}
function readGuide(input,online=false,articleUrl){
  offerCard.remove();
  popover.remove();
  onlineRead=online;
  $('paste-list').hidden=true;
  $('entry').value=input;
  feedback(online?'正在联网读取攻略与词条目录…':'正在检查本机攻略库…',true);
  send({import:input,online,articleUrl});
}
function pasteGuide(raw,online=false,articleUrl){
  if(!importDialog.open||$('go').disabled||!$('offer').hidden)return;
  if(!online)onlineRead=false;
  const links=parseGuideText(raw);
  if(links.length)$('entry').value=raw.slice(0,16384);
  const list=$('paste-list');
  list.hidden=true;
  if(!links.length){
    feedback('未识别到构筑。请使用支持平台的公开链接或暗黑核编号。',false,true);
    $('entry').focus();
  }else if(links.length===1)readGuide(links[0].input,online,articleUrl);
  else{
    list.hidden=false;
    list.replaceChildren(...links.map(l=>{
      const button=action(l.id+(l.n?' · 第 '+l.n+' 套':''),()=>readGuide(l.input,online,articleUrl),'secondary');
      button.type='button';
      return button;
    }));
    feedback('识别到 '+links.length+' 条攻略，请选择要读取的链接。',false);
  }
}
function beginGuide(){
  onlineRead=false;
  $('entry').value='';
  $('paste-list').hidden=true;
  dismissOffer();
}
$('replace').onclick=$('first-import').onclick=beginGuide;
$('open-source').onclick=()=>{if(build)send({guide:build.bd,action:'source'});};
$('open-article').onclick=()=>{if(build)send({guide:build.bd,action:'article'});};
$('entry').oninput=()=>{onlineRead=false;$('paste-list').hidden=true;feedback(importHint,false);};
$('paste-guide').onclick=async()=>{
  if(location.protocol!=='http:'||!navigator.clipboard?.readText)return send({paste_guide:true});
  try{pasteGuide(await navigator.clipboard.readText());}
  catch{feedback('无法访问剪贴板，请在输入框按 Ctrl + V。',false,true);}
};
document.addEventListener?.('paste',e=>{
  if(e.target!==$('entry')&&(e.target.isContentEditable||e.target.closest?.('input,textarea,select,dialog')||document.querySelector('dialog[open]')))return;
  if($('go').disabled)return;
  const raw=e.clipboardData?.getData('text/plain');
  if(!raw)return;
  e.preventDefault();
  if(!importDialog.open)beginGuide();
  $('entry').value=raw.slice(0,16384);
  pasteGuide(raw.slice(0,16384));
});
$('form').onsubmit=e=>{e.preventDefault();if(!$('go').disabled)pasteGuide($('entry').value,onlineRead);};
$('refresh').onclick=()=>{
  onlineRead=true;
  $('entry').value=build.source?.url||build.bd;
  feedback('正在检查攻略更新，当前配装仍然可用。',true);
  send({refresh:true,build_key:buildKey});
};
$('restore').onclick=()=>send({restore:true,build_key:buildKey});
function offerError(text){
  $('offer-note').textContent=text;
  $('offer-use').disabled=$('offer-save').disabled=false;
}
function selectOffer(i){
  chosenPlan=i;
  renderDiff();
  [...$('offer-options').children].forEach((el,j)=>el.setAttribute('aria-pressed',String(i===j)));
  $('offer-use').disabled=i==null;
  $('offer-save').disabled=offeredGuide.refresh&&i==null;
  const same=offeredGuide.local&&build?.bd===offeredGuide.b.bd&&variantIndex===i&&
    build.source?.revision===offeredGuide.b.source?.revision;
  $('offer-use').textContent=offeredGuide.local?(same?'当前使用中':'打开方案'):offeredGuide.restore?'恢复并使用':offeredGuide.refresh?'更新并使用':'导入并使用';
}
function previewGuide(ticket,b,index,local,refresh,previous=null,from=0,restore=false){
  offerTicket=ticket;
  const changed=new Set(),matches=[];
  if(previous&&refresh){
    const unique=new Map();
    for(const [j,v] of previous.variants.entries())unique.set(v.name,unique.has(v.name)?-1:j);
    for(const [j,v] of b.variants.entries()){
      const k=v.name&&b.variants.filter(s=>s.name===v.name).length===1?unique.get(v.name)??-1:-1;
      matches.push(k);
      if(k<0||JSON.stringify(previous.variants[k].source)!==JSON.stringify(v.source))changed.add(j);
    }
    if(index!=null&&matches[index]>=0)from=matches[index];
  }
  offeredGuide={b,local,refresh,previous,from,restore,changed,matches};
  $('import-title').textContent=restore?'恢复历史版本':refresh?'攻略更新对比':'导入攻略';
  feedback('',false);
  $('importer').hidden=true;
  $('offer').hidden=false;
  $('paste-list').hidden=true;
  $('variants').disabled=$('refresh').disabled=$('restore').disabled=$('replace').disabled=true;
  $('offer-online').hidden=!local;
  if(local&&!parseGuideText($('entry').value||'').some(l=>l.id===b.bd||l.input===b.source?.url))$('entry').value=b.source?.url||b.bd;
  $('offer-save').hidden=refresh&&(!previous||b.bd===build?.bd);
  $('offer-save').textContent=refresh?(restore?'仅恢复':'仅更新'):'仅收藏';
  $('offer-back').textContent=refresh?'取消':'返回';
  const {heading,credit}=splitTitle(b.title||b.bd);
  $('offer-seal').replaceChildren(seal(b.class));
  $('offer-title').textContent=heading;
  $('offer-source').textContent=[classes[b.class]||b.class,credit,b.source?.season!=null?'S'+b.source.season:'',b.source?.channel,!b.source?.url&&b.bd,b.variants.length+' 套方案'].filter(Boolean).join('  ·  ');
  const related=Array.isArray(b.source?.related)?parseGuideText(b.source.related.join('\n')):[];
  $('related-builds').hidden=!related.length;
  $('related-builds').replaceChildren(...related.map(l=>action('文内构筑 · '+l.id,()=>{dismissOffer();readGuide(l.input);},'secondary')));
  const issues=b.source?.issues||[];
  $('offer-note').textContent=(issues.length?'部分导入 · '+issues[0]+' 等 '+issues.length+' 项。':'')+
    (restore?'确认后将恢复整份攻略并启用所选方案。':refresh?'攻略内容或顺序有变化，请重新确认使用的方案。':local?'已在本机攻略库，可直接打开或联网读取最新版本。':'全部方案将保存到本机。仅收藏不会切换当前配装。');
  const skills=[...skillBook.values()].filter(s=>s.char===b.class);
  $('offer-options').replaceChildren(...b.variants.map((v,i)=>{
    const row=node('button','','plan-option');
    row.onclick=()=>selectOffer(i);
    const label=node('span','','plan-label');
    label.append(node('small',String(i+1).padStart(2,'0')),node('b',v.name||'方案 '+(i+1)));
    row.append(label);
    const bar=node('span','','plan-skills');
    const equipped=v.source?.equipSkills;
    for(const skill of Array.isArray(equipped)?equipped:[]){
      if(!skill)continue;
      const info=skills.find(s=>s.key&&s.key===skill.key)||skills.find(s=>s.icon&&s.icon===skill.icon);
      if(!info)continue;
      const icon='skill-'+(skill.icon||info.icon);
      const img=art(icon,'loadout-icon',info.name);
      hoverCard(img,info.name,skill.rank?'等级 '+skill.rank:'主动技能',skillDescription(info,skill.rank||1),icon);
      // Opening the modal under a stationary pointer should not cover the choices.
      img.onpointermove=e=>{if(!popover.isConnected)img.onfocus(e);};
      img.onpointerenter=null;
      bar.append(img);
    }
    if(!bar.children.length)bar.textContent='未提供技能栏';
    row.append(bar);
    const gear=node('span','','plan-gear');
    let count=0;
    for(const item of gearRows(v)){
      const src=planItem(item,v), grade=itemGrade(src,b);
      if(!['mythic','unique'].includes(grade))continue;
      if(grade==='mythic')count++;
      const mark=equipmentMark(item,v,b);
      mark.setAttribute('aria-label',item.name);
      mark.onpointermove=()=>{
        if(offerCard.isConnected)return;
        itemCard(item,false,b,v,offerCard);
        importDialog.append(offerCard);
        placeItem(mark,offerCard);
      };
      mark.onpointerleave=mark.onpointerdown=()=>offerCard.remove();
      gear.append(mark);
    }
    if(count)gear.prepend(node('small','神话 × '+count));
    if(!gear.children.length)gear.textContent='无暗金装备记录';
    row.append(gear,node('span','✓','plan-check'));
    return row;
  }));
  selectOffer(index);
  editor(true);
  $('offer-title').focus();
  $('offer-options').scrollTop=0;
  if(index!=null)$('offer-options').children[index]?.scrollIntoView?.({block:'nearest'});
}
$('offer-options').onscroll=()=>{popover.remove();offerCard.remove();};
$('offer-back').onclick=()=>offeredGuide?.previous&&offeredGuide.refresh?cancelGuide():send({offer_ticket:offerTicket});
$('offer-online').onclick=()=>readGuide($('entry').value||offeredGuide.b.bd,true);
function acceptOffer(save){
  if(offerTicket==null||(!save&&chosenPlan==null))return;
  $('offer-save').disabled=$('offer-use').disabled=true;
  if(save&&offeredGuide?.refresh)send({offer_ticket:offerTicket,choose_index:chosenPlan,save_update:true});
  else send({offer_ticket:offerTicket,choose_index:chosenPlan??0,favorite_only:save});
}
$('offer-use').onclick=()=>acceptOffer(false);
$('offer-save').onclick=()=>acceptOffer(true);
function variant() { return build.variants[variantIndex]; }
function planName(name,index) {
  return name === '方案 ' + (index + 1) ? name : '第 ' + (index + 1) + ' 套 · ' + name;
}
function emptyText(page) {
  const v=variant(),src=v.source;
  if (page==='warplan' && Object.keys(src?.warplan || {}).length && !warBranches.length)
    return '战争计划目录未能读取，请刷新配装。';
  if (page==='gear' && talismanModel(v,build)) return '此方案仅配置了护身符栏。';
  // A warning in a different variant or module says nothing about this tab.
  const key={gear:'gear',skills:'skill',boards:'paragon',merc:'mercenary',warplan:'warplan'}[page];
  const supplied=Object.values(src?.[key]??{}).some(x=>x && !x.deleted);
  if (!src || supplied || (page==='skills' && v.unmatched)) return '本次未读到可展示的' + pages[page].title + '，请核对攻略或刷新配装。';
  return pages[page].empty;
}
// Match the nine game tabs by key even if the imported catalog is shuffled.
const warOrder = ['General','Whispers','NightmareDungeons','Helltide','Undercity',
  'BossLair','InfernalHordes','Pit','Seasonal_General'].map(k=>'Warplans_'+k);
let warBranches = [];
function warPlan(item, i = variantIndex) { return item.plans[i]; }
function warTotal(plan) { return Object.values(plan).reduce((a,b)=>a+b,0); }
function warMap(branch, plan, host, mini=false) {
  const svg=vector;
  function warText(n) {
    const key=branch.key+'/'+n.id, meta=artMeta.war?.[key];
    const desc=meta?.name===n.name && meta.icon===n.icon ? meta.desc : '';
    return localized('war',key,{name:n.name,desc});
  }
  const nodes = [...branch.nodes].sort((a,b)=>a.y-b.y || a.x-b.x);
  const positions = new Map(nodes.map(n=>[n.id,{x:n.x*.1,y:n.y*.1875}]));
  const axis = key => {
    const values = [...positions.values()].map(p=>p[key]);
    return [Math.min(...values)-42,Math.max(...values)+42];
  };
  const [l,r] = axis('x'), [t,b] = axis('y');
  const chart = svg('svg',{viewBox:[l,t,r-l,b-t].join(' '),class:'war-chart',role:'group','aria-label':branch.name+'攻略加点图'});
  const grid = node('div','','plan-grid'), list = node('div','','plan-list');
  const info = node('p','金色数字为攻略目标点数，菱形为选择节点。','plan-caption');
  info.setAttribute('aria-live','polite');
  const parts = new Map();
  function highlight(n) {
    for (const [id,els] of parts) for (const el of els) el.classList.toggle('pointed',id===n.id);
    const meta=warText(n);
    info.textContent = meta.name+' · '+(plan[n.id] ? '攻略 '+plan[n.id]+' 点' : '攻略未选')+
      ' · 上限 '+n.ranks+' 点'+(n.type==='choice' ? ' · 选择节点' : '')+
      (meta.desc?'\n'+readable(meta.desc):'');
  }
  const lit=new Set(nodes.filter(n=>plan[n.id]||n.type==='root').map(n=>n.id));
  const joints=new Set(nodes.filter(n=>n.type==='joint').map(n=>n.id));
  for(const [a,b] of branch.edges){
    if(lit.has(a)&&joints.has(b))lit.add(b);
    if(lit.has(b)&&joints.has(a))lit.add(a);
  }
  for (const [a,b] of branch.edges) {
    const u=positions.get(a), v=positions.get(b);
    chart.append(svg('line',{x1:u.x,y1:u.y,x2:v.x,y2:v.y,class:lit.has(a)&&lit.has(b)?'lit':''}));
  }
  for (const n of nodes) {
    const {x,y} = positions.get(n.id);
    const rank = plan[n.id];
    const group = svg('g',{transform:'translate('+x+' '+y+')',class:rank?'planned':n.type});
    chart.append(group);
    if (n.type==='joint') { group.append(svg('circle',{r:8})); continue; }
    const diamond = n.type==='choice' || n.type==='root';
    group.append(diamond ? svg('path',{d:'M0 -36 L36 0 L0 36 L-36 0 Z'}) : svg('circle',{r:28}));
    const root=n.type==='root',choice=n.type==='choice',icon=root?branch.rootIcon:n.icon;
    if(icon){
      group.append(sprite('rim-'+(root?'root':(choice?'choice':'war')+(rank?'On':'')),diamond?78:67));
      group.append(sprite('war-'+icon,diamond?36:42));
    }
    if(rank){
      group.append(svg('rect',{x:3,y:6,width:37,height:36,rx:6}),vtext(21,23,rank));
    }else if(root&&!icon)group.append(vtext(0,0,'起'));
    if (root) continue;
    const meta=warText(n);
    hoverCard(group,meta.name,(rank||0)+' / '+n.ranks+' 点',
      readable(meta.desc),icon?'war-'+icon:null);
    if (mini) continue;
    const showCard=group.onpointerenter;
    group.onpointerenter=e=>{highlight(n);showCard(e);};
    group.onclick = ()=>highlight(n);
    parts.set(n.id,[group]);
    if (!rank) continue;
    const button = node('button','','plan-node');
    const label=node('span',meta.name);
    if(icon)label.prepend(art('war-'+icon,'ability'));
    button.append(label,node('strong',rank+' 点'));
    button.onpointerenter = button.onfocus = button.onclick = ()=>highlight(n);
    parts.get(n.id).push(button);
    list.append(button);
  }
  if(mini){host.append(chart);return;}
  grid.append(chart,list);
  host.append(grid,info);
}
function warDetail(item) {
  const active = warPlan(item);
  if (!active) detail.append(node('p',active===false ?
    '此分支数据未通过校验，请刷新配装。' : '当前方案未提供此分支加点，游戏内不显示目标。','plan-notice'));
  const alternatives = item.plans.flatMap((plan,i)=>plan && i!==variantIndex ? [i] : []);
  const body = node('div','');
  function preview(i) {
    body.replaceChildren();
    const plan = warPlan(item,i);
    if (!plan) return;
    const summary = Object.keys(plan).length+' 个节点 · '+warTotal(plan)+' 点';
    body.append(node('h4',(i===variantIndex?'当前方案':'仅预览第 '+(i+1)+' 套，不改变游戏高亮')+'　'+summary));
    body.append(action('放大路线',()=>{
      const dialog=node('dialog','','war-zoom');
      dialog.append(action('关闭',()=>dialog.close()),node('h3',item.name+' · 第 '+(i+1)+' 套'));
      warMap(item,plan,dialog);
      dialog.onclose=()=>dialog.remove();
      document.body.append(dialog);
      dialog.showModal();
    }));
    warMap(item,plan,body);
  }
  if (alternatives.length) {
    const select = document.createElement('select');
    select.id = 'plan-preview';
    select.setAttribute('aria-label','预览分支加点方案');
    select.append(new Option(active ? '当前方案 · 第 '+(variantIndex+1)+' 套' : '选择其他方案查看加点',variantIndex));
    for (const i of alternatives) select.append(new Option(planName(build.variants[i].name,i),i));
    select.onchange = ()=>{
      preview(Number(select.value));
      if (wide.matches) detail.scrollIntoView({block:'nearest'});
    };
    const label = node('label','分支预览','plan-switch');
    label.append(select);
    detail.append(label);
  }
  detail.append(body);
  preview(variantIndex);
}

// Older imports kept only weapons and affix targets in gearAffixes.
// Restore named slots in the reader without adding synthetic affix targets to the overlay.
function gearRows(v) {
  const rows=v.gearAffixes||[];
  const missing=[];
  for(const [id,slot] of Object.entries(fixedSlots)){
    const src=v.source?.gear?.[id];
    if(typeof src?.name==='string' && src.name && !rows.some(row=>row.slot===slot))
      missing.push({slot,name:src.name,labels:[]});
  }
  for(const id of weaponIds){
    const src=v.source?.gear?.[id];
    if(!src?.name || weaponLabels.has(src.itemType))continue;
    const labels=gearList(src.mods).map(m=>build.gearMods?.[m?.name]).filter(m=>m?.label)
      .map(m=>m.label+(m.tempered?'（回火）':''));
    missing.push({slot:'武器 '+id,displaySlot:id,name:src.name,labels});
  }
  return missing.length ? [...missing,...rows] : rows;
}
function items(page) {
  if(page==='gear')return gearRows(variant());
  if(page==='merc') {
    const plan=variant().source?.mercenary;
    return [plan?.primary,plan?.reinforcement].filter(Boolean);
  }
  if(page==='warplan')return gameText?warBranches.map(b=>({...b,name:gameText.branches?.[b.key]||b.name})):warBranches;
  return variant()[pages[page].key] || [];
}
function boardName(id) { return gameText?.boards?.[id] || build.paragonBoards?.[id]?.name || id; }
function glyphName(g) {
  const key=gameText?.glyphKeys?.[build.class]?.[g.name];
  return gameText?.glyphsByClass?.[build.class]?.[key] || gameText?.glyphs?.[key] || g.name;
}
function skillName(item) {
  const n=gameText&&trees[build.class]?.nodes?.find(node=>node.id===item.id);
  if(n&&skillInfo(n)?.name)return skillInfo(n).name;
  if (item.kind !== 'minor' && item.kind !== 'major') return item.name;
  const base = items('skills').find(n => n.kind === 'skill' && n.name === item.name);
  const kind = item.kind === 'minor' ? '次级分支' : '主要分支';
  const dx = item.x - base?.x, dy = item.y - base?.y;
  if (!Number.isFinite(dx + dy) || (!dx && !dy)) return item.name + ' · ' + kind + ' #' + item.id;
  const direction = ['右','右下','下','左下','左','左上','上','右上'][(Math.round(Math.atan2(dy,dx) / (Math.PI/4)) + 8) % 8];
  return item.name + ' · ' + direction + '侧' + kind;
}
function rowText(item, index) {
  if (category === 'gear') return [slotName(item.slot), itemName(item,sourceItem(item))];
  if (category === 'skills') return [item.points + (item.maxRanks ? ' / ' + item.maxRanks : ' 点'), skillName(item)];
  if (category === 'warplan') {
    const plan = warPlan(item);
    return [plan ? warTotal(plan)+' 点' : plan===false ? '待核对' : '未提供',item.name];
  }
  return ['盘 ' + (index + 1), boardName(item.id)];
}

function boardMap(board) {
  const cells = build.paragonBoards?.[board.id]?.cells;
  if (cells?.length !== 441) return;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 252;
  canvas.setAttribute('role','img');
  canvas.setAttribute('aria-label',boardName(board.id) + '选点示意图，按攻略方向显示');
  const ctx = canvas.getContext('2d');
  const selected = new Set((board.selected || []).map(cell=>cell.join(',')));
  const sockets = new Set((board.glyphs || []).map(g=>g.cell?.join(',')));
  cells.forEach((type, i) => {
    if (!type) return;
    let r = Math.floor(i / 21), c = i % 21;
    const key = [r,c].join(',');
    const picked = selected.has(key), socket = sockets.has(key), gate = type === 6 && picked;
    for (let turn=0; turn<(board.rotation || 0)%4; turn++) [r,c] = [c,20-r];
    const x = 6+c*12, y = 6+r*12;
    ctx.fillStyle = socket ? '#bf9bee' : gate ? '#60c9ce' : picked ? '#ecc37f' : '#504a43';
    const radius = socket || gate ? 5 : picked ? 3.8 : 2;
    ctx.fillRect(x-radius,y-radius,radius*2,radius*2);
  });
  const figure = document.createElement('figure');
  figure.append(canvas,node('figcaption','金色 · 选点　紫色 · 雕文　青色 · 接门'));
  detail.append(figure);
}
const gates = {'0,-1':'上门','1,0':'右门','0,1':'下门','-1,0':'左门'};
function addFacts(title, entries) {
  detail.append(node('h4',title));
  const list = document.createElement('ul');
  for (const entry of entries) list.append(node('li',entry));
  detail.append(list);
}
function coreUpdated(bd, keys) {
  if (build?.bd !== bd) return;
  build.coreAffixes = keys;
  for (const label of $('reader').querySelectorAll('.core-affix')) {
    label.firstElementChild.checked = keys.includes((label.dataset.stat||label.textContent).replace(/（回火）$/, ''));
  }
}
function boardLinks(board) {
  return board.connections ?? (board.connection ? [board.connection] : []);
}
function partialBoardText() {
  const first=variant().paragon?.[0];
  return build.paragonBoards?.[first?.id]?.cells?.includes(7)
    ? '部分巅峰盘未配置接门，按单盘展示。' : '起始盘未配置，仅展示已配置的巅峰盘。';
}
function boardDetail(board, index) {
  const boards = items('boards');
  const links = [];
  const line = (from, to, dir) => {
    if (!Array.isArray(dir) || !gates[dir.join(',')]) return;
    const opposite = dir.map(n=>-n);
    links.push(boardName(from) + ' ' + gates[dir.join(',')] + ' → ' + boardName(to) + ' ' + gates[opposite.join(',')]);
  };
  for (const link of boardLinks(board)) line(link.parent,board.id,link.direction);
  for (const child of boards) {
    for (const link of boardLinks(child)) if (link.parent === board.id) line(board.id,child.id,link.direction);
  }
  const glyphs = (board.glyphs || []).map(g=>glyphName(g) + (g.rank == null ? '' : ' · 等级 ' + g.rank));
  detail.append(node('p',(board.selected?.length || 0) + ' 个已选节点' + (index === 0 && variant().paragonTopologyComplete ? ' · 起始盘' : '')));
  boardMap(board);
  addFacts('雕文',glyphs.length ? glyphs : ['攻略未标注雕文']);
  addFacts('接门',links.length ? links : ['暂无已确认的连接']);
  if (variant().paragonPartial) detail.append(node('p',partialBoardText()));
  else if (variant().paragonTopologyComplete === false) detail.append(node('p','部分盘面连接尚未确认。'));
}
function renderDetail(hoverIndex,inlay=Number.isInteger(hoverIndex)?undefined:choices.inlay) {
  updateGuidance();
  const index = Number.isInteger(hoverIndex) ? hoverIndex : choices[category];
  const item = items(category)[index];
  detail.remove();
  const rows = $('slots').children;
  for (let i=0; i<rows.length; i++) {
    const targets=[rows[i].firstElementChild,...(rows[i].querySelectorAll?.('.inlay')||[])];
    targets.forEach((button,j)=>{
      const expanded=i===index && j===(inlay==null?0:inlay+1);
      button.setAttribute('aria-expanded',String(expanded));
      if(expanded)button.setAttribute('aria-controls',detail.id);
      else button.removeAttribute('aria-controls');
    });
  }
  detail.removeAttribute('popover');
  delete detail.dataset.grade;
  if(category==='gear'){
    const host=$('detail-host');
    if(rows.length && !host.firstElementChild)host.append(emblem());
    const socket=index-rows.length;
    let button;
    for(const mark of $('talisman')?.querySelectorAll?.('button')||[]){
      const expanded=Number(mark.dataset.slot)===socket;
      mark.setAttribute('aria-expanded',String(expanded));
      if(expanded)button=mark;
    }
    const pinned=!Number.isInteger(hoverIndex);
    if(button)talismanCard(talismanModel(variant(),build),socket,pinned);
    else if(!item)return;
    else if(inlay==null)itemCard(item,pinned);
    else socketCard(socketEntries(item)[inlay],item,pinned);
    button??=inlay==null?rows[index].firstElementChild:rows[index].querySelectorAll('.inlay')[inlay];
    if(pinned){
      const close=node('button','×','dismiss-piece');
      close.setAttribute('aria-label','关闭装备详情');
      close.onclick=()=>{choices.gear=-1;choices.inlay=undefined;renderDetail();button.focus({preventScroll:true});};
      detail.append(close);
    }
    detail.setAttribute('popover','manual');
    $('reader').append(detail);
    detail.showPopover?.();
    placeItem(button);
    document.fonts?.ready.then(()=>{
      if(detail.isConnected&&button.isConnected&&button.getAttribute('aria-expanded')==='true')placeItem(button);
    });
    return;
  }
  if (!item) return;
  const [label,name] = rowText(item,index);
  detail.replaceChildren();
  if(category!=='warplan')detail.append(node('span',pages[category].title,'detail-label'));
  detail.append(node('h3',name));
  if (category==='skills') {
    addFacts('攻略投入',[item.points + ' 点']);
    if (item.maxRanks != null) detail.append(node('p','节点等级上限：' + item.maxRanks));
  } else if (category==='warplan') warDetail(item);
  else boardDetail(item,index);
  // The detail pane scrolls on its own, so a new item starts at its top.
  if (wide.matches) $('detail-host').scrollTop = 0;
  (wide.matches ? $('detail-host') : rows[index]).append(detail);
  if (category==='warplan' && wide.matches) detail.scrollIntoView({block:'nearest'});
}
// Shared read-only viewport. Coordinates stay in the source map's coordinate system.
function vector(tag, attrs={}) {
  const el = document.createElementNS('http://www.w3.org/2000/svg',tag);
  for (const [key,value] of Object.entries(attrs)) el.setAttribute(key,String(value));
  return el;
}
function vtext(x,y,text,cls='') {
  const t=vector('text',{x,y,class:cls,'text-anchor':'middle','dominant-baseline':'central'});
  t.textContent=text;
  return t;
}
function sprite(key,size) {
  return vector('image',{x:-size/2,y:-size/2,width:size,height:size,href:artUrl(key)});
}
const popover=node('aside','','node-popover');
function hoverCard(mark,name,subtitle,body,icon) {
  function open(e) {
    if(e.buttons || e.pointerType==='touch')return;
    const rect=mark.getBoundingClientRect();
    const host=mark.closest('dialog')||document.body;
    popover.setAttribute('role','tooltip');
    popover.replaceChildren();
    if(icon)popover.append(art(icon,'ability'));
    popover.append(node('h3',name),node('strong',subtitle));
    if(body)popover.append(node('p',body));
    host.append(popover);
    const w=popover.offsetWidth,h=popover.offsetHeight;
    const x=rect.right+14+w<innerWidth ? rect.right+14 : rect.left-14-w;
    popover.style.left=Math.max(8,Math.min(innerWidth-w-8,x))+'px';
    popover.style.top=Math.max(8,Math.min(innerHeight-h-8,rect.top-h*.3))+'px';
  }
  mark.onpointerenter=open;
  mark.onfocus=open;
  mark.onpointerleave=mark.onblur=mark.onpointerdown=()=>popover.remove();
}
function action(text,handler,cls='map-action') {
  const b=node('button',text,cls);
  b.onclick=handler;
  return b;
}
function interactiveMark(group,label,handler) {
  group.setAttribute('aria-label',label);
  group.setAttribute('role','button');
  group.setAttribute('tabindex',0);
  group.onclick=handler;
  group.onkeydown=e=>{
    if(e.key==='Enter'||e.key===' '){e.preventDefault();handler();}
  };
}
function viewport(bounds,caption,tree=false) {
  const [l,t,width,height]=bounds;
  const frame=node('div','','atlas-view');
  const svg=vector('svg',{'aria-label':caption,tabindex:0});
  const plane=vector('g');
  svg.append(plane);
  const tools=node('div','','map-tools');
  frame.append(svg,tools);
  let x,y,w,h,drag;
  const meter=node('span','','scale-meter');
  const spanX=2200;
  const ratio=()=>svg.clientHeight/Math.max(1,svg.clientWidth)||.6;
  function constrain(pos,min,length,span){
    return span>=length ? min+length/2 : Math.max(min+span/2,Math.min(min+length-span/2,pos));
  }
  function set(cx,cy,sw,sh) {
    w=sw; h=sh;
    x=Math.max(l,Math.min(l+width,cx));
    y=Math.max(t,Math.min(t+height,cy));
    if(tree){
      x=constrain(cx,l,width,w);
      y=constrain(cy,t,height,h);
      meter.textContent=Number((spanX/w).toFixed(2))+'×';
      tools.firstElementChild.disabled=w>=spanX;
      tools.children[2].disabled=w<=spanX/2;
    }
    svg.setAttribute('viewBox',[x-w/2,y-h/2,w,h].join(' '));
  }
  function reset(){
    if(tree)return set(0,t+spanX*ratio()/2,spanX,spanX*ratio());
    set(l+width/2,t+height/2,width,height);
  }
  function focus(cx,cy,span){
    if(tree)return set(cx,cy,w,w*svg.clientHeight/Math.max(1,svg.clientWidth));
    const ratio=svg.clientWidth/Math.max(1,svg.clientHeight)||1;
    set(cx,cy,span*Math.max(1,ratio),span*Math.max(1,1/ratio));
  }
  function zoom(factor,px=x,py=y){
    const rect=svg.getBoundingClientRect(),scale=svg.getScreenCTM()?.a;
    if(!scale||!rect.width)return;
    const sw=rect.width/scale,sh=rect.height/scale;
    const k=tree?Math.min(spanX,Math.max(spanX/2,sw*factor))/sw:Math.max(Math.min(width,height)/18/Math.min(sw,sh),
      Math.min(factor,Math.max(width/sw,height/sh)*1.12));
    set(px+(x-px)*k,py+(y-py)*k,sw*k,sh*k);
  }
  svg.onwheel=e=>{
    e.preventDefault();
    const p=new DOMPoint(e.clientX,e.clientY).matrixTransform(svg.getScreenCTM().inverse());
    zoom(Math.exp(Math.sign(e.deltaY)*.18),p.x,p.y);
  };
  svg.onpointerdown=e=>{
    if(e.button!==0)return;
    drag={id:e.pointerId,sx:e.clientX,sy:e.clientY,x,y,scale:svg.getScreenCTM().a};
  };
  svg.onpointermove=e=>{
    if(!drag||e.pointerId!==drag.id)return;
    const dx=e.clientX-drag.sx,dy=e.clientY-drag.sy;
    if(!svg.hasPointerCapture(e.pointerId)&&Math.hypot(dx,dy)<4)return;
    svg.setPointerCapture(e.pointerId);
    set(drag.x-dx/drag.scale,drag.y-dy/drag.scale,w,h);
  };
  svg.onpointerup=svg.onpointercancel=()=>{drag=null;};
  svg.ondblclick=reset;
  svg.onkeydown=e=>{
    const delta={ArrowUp:[0,-1],ArrowDown:[0,1],ArrowLeft:[-1,0],ArrowRight:[1,0]}[e.key];
    if(delta){e.preventDefault();set(x+delta[0]*w/8,y+delta[1]*h/8,w,h);}
  };
  tools.append(action('−',()=>zoom(1.25)),action(tree?'复位':'全图',reset),action('＋',()=>zoom(.8)));
  if(tree){
    tools.append(meter);
    frame.classList.add('tree-map');
    frame.resizeMap=()=>{
      const top=y-h/2;
      set(x,top+w*ratio()/2,w,w*ratio());
    };
  }
  reset();
  return {frame,plane,focus,reset,tools};
}
function mountAtlas(map,rail,nav) {
  const layout=$('atlas');
  layout.hidden=false;
  $('slots').parentElement.hidden=true;
  layout.replaceChildren(map.frame,rail);
  if(nav)layout.append(nav);
}
function pointBounds(points,pad) {
  const xs=points.map(p=>p[0]),ys=points.map(p=>p[1]);
  const x=Math.min(...xs)-pad,y=Math.min(...ys)-pad;
  return [x,y,Math.max(...xs)-x+pad,Math.max(...ys)-y+pad];
}
function skillInfo(n) {
  const r=n.reward,base=skillBook.get(r?.id);
  if(!base||base.char!==build.class)return null;
  return skillText(base,r.mod);
}
function skillIcon(info,selected) {
  if(info.icon!==3271654496)return info.icon;
  return ['Werewolf','Werebear','Human'].includes(info.engName)
    ? info.engName+(selected?'On':'') : null;
}
function skillDescription(info,rank) {
  const def=info?.rankedDesc||info;
  const text=Array.isArray(def?.desc)?def.desc.join('\n'):def?.desc;
  return readable(text).replace(/\{(val\d+)\}/g,(_,key)=>(def?.vals||def)?.[key]?.[rank-1]??'—');
}
let treeResize;
function skillTree(entries) {
  const tree=trees[build.class];
  if(!tree?.nodes?.length || !entries.length)return false;
  const {nodes,connections}=tree;
  const xy=p=>[p.x*.1299629623,p.y*.2437424455];
  const positions=nodes.map(n=>xy(n.pos));
  const selected=new Map(entries.map((n,i)=>[n.id,i]));
  const indexes=new Map(nodes.map((n,i)=>[n.id,i]));
  // A changed source can re-use a node ID. Keep the list if positions or ownership drift.
  for(const n of entries) {
    const i=indexes.get(n.id);
    if(i==null || !skillInfo(nodes[i]) || Math.abs(positions[i][0]+1277.46-n.x)>.2 ||
       Math.abs(positions[i][1]+2558.42-n.y)>.2)return false;
  }
  const map=viewport([-1300,-2370,2600,4590],'技能树 · 拖动平移，滚轮缩放',true);
  const background=sprite('bg-'+build.class,4600);
  background.setAttribute('class','tree-backdrop');
  background.setAttribute('y',-2440);
  map.plane.append(background);
  const rail=node('div','','atlas-side'),nav=node('div','','skill-nav');
  const marks=new Map(),buttons=new Map();
  const hubs=nodes.filter(n=>n.root===1).sort((a,b)=>a.requiredLevel-b.requiredLevel);
  const hot=new Set(nodes.flatMap((n,i)=>selected.has(n.id)||n.root===1?[i]:[]));
  for(const {node1:a,node2:b} of connections) {
    if(selected.has(nodes[a].id)&&nodes[b].root===2)hot.add(b);
    if(selected.has(nodes[b].id)&&nodes[a].root===2)hot.add(a);
  }
  const wires=vector('g',{class:'wires'}),lit=vector('g',{class:'wires lit'});
  map.plane.append(wires,lit);
  for(const {node1:a,node2:b,corners} of connections){
    const points=[positions[a],...(corners||[]).map(xy),positions[b]];
    (hot.has(a)&&hot.has(b)?lit:wires).append(vector('polyline',{points:points.join(' ')}));
  }
  function pick(n,center=true) {
    const item=entries[selected.get(n.id)],info=skillInfo(n);
    if(!info)return;
    for(const [id,g] of marks)g.classList.toggle('focused',id===n.id);
    for(const [id,b] of buttons)b.setAttribute('aria-pressed',String(id===n.reward.id));
    if(center)map.focus(...positions[indexes.get(n.id)],740);
    const base=skillText(skillBook.get(n.reward.id));
    const head=node('div','','art-heading');
    if(skillIcon(info,item))head.append(art('skill-'+skillIcon(info,item),'ability'));
    head.append(node('h3',info.name));
    rail.replaceChildren(head,node('small',n.reward.mod!=null?base.name+' · 分支':'主动技能'),
      node('h4',item?'攻略等级　'+item.points+' / '+item.maxRanks:'攻略未选'));
    const description=skillDescription(info,item?.points||1);
    if(description)rail.append(node('p',description));
    const related=entries.map(v=>nodes[indexes.get(v.id)]).filter(m=>m.reward.id===n.reward.id);
    if(related.length)rail.append(node('h4','本组攻略目标'));
    for(const m of related){
      const target=entries[selected.get(m.id)],meta=skillInfo(m);
      const b=action('',()=>pick(m),'target-row');
      b.title=skillName(target);
      if(skillIcon(meta,true))b.append(art('skill-'+skillIcon(meta,true),'ability'));
      b.append(node('span',meta.name),node('strong',target.points+' / '+target.maxRanks));
      rail.append(b);
    }
    rail.scrollTop=0;
    if(item)choices.skills=selected.get(n.id);
    updateGuidance();
  }
  const front=vector('g');
  nodes.forEach((n,i)=>{
    const [x,y]=positions[i],item=entries[selected.get(n.id)],meta=skillInfo(n);
    const hub=n.root===1,active=n.reward?.mod==null,major=n.reward?.mod>=2686060809;
    const size=hub?88:active?(item?95:76):major?58:46,r=size/2;
    const g=vector('g',{transform:'translate('+x+' '+y+')',class:'talent'+(item?' chosen':'')+(hub?' hub':'')});
    if(!hub&&!meta){
      g.append(vector('circle',{r:7,class:hot.has(i)?'spark':'junction'}));
    }else{
      const icon=hub?build.hubs?.[hubs.indexOf(n)]?.icon:skillIcon(meta,item);
      const shape=active||major?vector('rect',{x:-r,y:-r,width:size,height:size,rx:7,transform:major?'rotate(45)':''}):vector('circle',{r});
      const rim=hub?'hub':active?(item?'lit':'base'):(item?'modOn':'mod');
      g.append(shape,sprite('rim-'+rim,size*1.12));
      if(icon){
        const image=sprite((hub?'hub-':'skill-')+icon,size*(hub ? .61 : major ? .76 : .80));
        if(major)image.style.clipPath='polygon(50% 0,100% 50%,50% 100%,0 50%)';
        g.append(image);
      }
      if(meta)interactiveMark(g,meta.name+' · '+(item?item.points+'/'+item.maxRanks:'攻略未选')+'\n'+
        skillDescription(meta,item?.points||1),()=>pick(n,false));
      if(meta)hoverCard(g,meta.name,item?'攻略等级 '+item.points+' / '+item.maxRanks:'攻略未选',
        skillDescription(meta,item?.points||1),icon?'skill-'+icon:null);
      if(item){
        const label=item.points+'/'+item.maxRanks;
        g.append(vector('rect',{x:-31,y:r-5,width:62,height:30,rx:5,class:'rank-bg'}),vtext(0,r+10,label,'rank'));
        if(active)g.append(vtext(0,r+46,meta?.name||item.name,'skill-name'));
      }
      marks.set(n.id,g);
    }
    (item?front:map.plane).append(g);
  });
  map.plane.append(front);
  for(const item of entries.filter(n=>n.kind==='skill')){
    const n=nodes[indexes.get(item.id)],info=skillInfo(n);
    const b=action('',()=>pick(n),'skill-jump');
    if(info.icon)b.append(art('skill-'+info.icon,'ability'));
    b.append(node('span',info.name),node('small',item.points+'/'+item.maxRanks));
    nav.append(b);buttons.set(n.reward.id,b);
  }
  mountAtlas(map,rail,nav);
  map.reset();
  treeResize?.disconnect();
  treeResize=new ResizeObserver(map.frame.resizeMap);
  treeResize.observe(map.frame);
  const first=entries.find(n=>n.kind==='skill' && n.points===n.maxRanks)||entries[0];
  pick(nodes[indexes.get(first.id)],false);
  return true;
}

function boardAtlas(boards) {
  if(!boards.length||!variant().paragonTopologyComplete||!artMeta.boards)return false;
  const centers=new Map();
  for(const board of boards){
    if(!build.paragonBoards?.[board.id]?.cells)return false;
    let center;
    for(const link of boardLinks(board)){
      const origin=centers.get(link.parent);
      if(!origin)return false;
      const point=origin.map((x,i)=>x+460*link.direction[i]);
      if(center && center.some((x,i)=>x!==point[i]))return false;
      center=point;
    }
    centers.set(board.id,center||[0,0]);
  }
  const map=viewport(pointBounds([...centers.values()],246),'巅峰盘完整连接路线');
  map.frame.classList.add('board-field');
  const rail=node('div','','atlas-side'),info=node('div','','cell-info');
  const spent=boards.reduce((sum,b)=>sum+b.selected.length,0);
  rail.append(node('h3','巅峰等级 300'),node('small','已花费 '+spent+' 点　可用 '+Math.max(0,342-spent)+' 点'));
  const coords=([x,y],r,c,turns)=>{
    for(let i=0;i<turns;i++)[r,c]=[c,20-r];
    return [x+(c-10)*20,y+(r-10)*20];
  };
  function edge([x1,y1],[x2,y2],cls){
    map.plane.append(vector('line',{x1,y1,x2,y2,class:cls}));
  }
  function select(board){
    for(const b of rail.querySelectorAll('button'))b.setAttribute('aria-pressed',String(b.dataset.id===board.id));
    info.replaceChildren(node('h4',boardName(board.id)+' · '+board.selected.length+' 个目标节点'));
  }
  boards.forEach((board,i)=>{
    const center=centers.get(board.id),[x,y]=center;
    const cells=build.paragonBoards[board.id].cells,def=artMeta.boards[board.id];
    const pos=k=>coords(center,Math.floor(k/21),k%21,board.rotation);
    const selected=new Set(board.selected.map(([r,c])=>r*21+c));
    for(const link of boardLinks(board)){
      const [dx,dy]=link.direction;
      edge([x-260*dx,y-260*dy],[x-200*dx,y-200*dy],'gate-link');
    }
    const name=(i+1)+' · '+boardName(board.id);
    const jump=action('',()=>{select(board);map.focus(x,y,490);},'board-jump');
    jump.dataset.id=board.id;
    jump.append(node('strong',name),node('small',(board.rotation||0)*90+'°'));
    for(const g of board.glyphs||[]){
      const id=artMeta.glyphs[build.class]?.[g.name];
      if(id)jump.append(art('glyph-'+id,'rune'));
      jump.append(node('span',glyphName(g)+(g.rank==null?'':' · Lv.'+g.rank)));
    }
    rail.append(jump);
    const plate=vector('rect',{x:x-210,y:y-210,width:420,height:420,class:'board-plate'});
    map.plane.prepend(plate);
    map.plane.append(vtext(x-208,y-218,name+' · 旋转 '+(board.rotation||0)+' 次','board-label'));
    for(const k of selected){
      if(k%21<20&&selected.has(k+1))edge(pos(k),pos(k+1),'route');
      if(selected.has(k+21))edge(pos(k),pos(k+21),'route');
    }
    cells.forEach((type,k)=>{
      if(!type)return;
      const [cx,cy]=pos(k),on=selected.has(k);
      const g=board.glyphs?.find(a=>a.cell[0]*21+a.cell[1]===k);
      const icon=g&&artMeta.glyphs[build.class]?.[g.name];
      const data=def?.name===build.paragonBoards?.[board.id]?.name&&artMeta.cells[def.cells[k]];
      const [column,title,desc]=data||[];
      const label=(g&&glyphName(g))||(title&&!title.includes('_')?title:['','普通节点','魔法节点','稀有节点','传奇节点','雕文插槽','接门','起点'][type]);
      const mark=vector('g',{transform:'translate('+cx+' '+cy+')',class:'cell kind-'+type+(on?' chosen':'')});
      const size=type>=4?21:type===3?17:14;
      const rim=['','plain','blue','rare','legend','socket','plain','plain'][type];
      mark.append(vector('circle',{r:size/2}),sprite('rim-'+rim+(on?'On':''),20));
      const symbol=icon?'glyph-'+icon:column>=0?'cell-'+def.cells[k]:null;
      if(symbol)mark.append(sprite(symbol,icon?30:size*.78));
      hoverCard(mark,label,(g?.rank?'等级 '+g.rank+' · ':'')+(on?'攻略目标':'攻略未选'),readable(desc),symbol);
      const show=()=>{
        select(board);
        info.append(node('strong',label+(g?.rank!=null?' · Lv.'+g.rank:'')),node('p',readable(desc||'')),node('small',on?'攻略目标':'攻略未选'));
      };
      interactiveMark(mark,label+' '+readable(desc||''),show);
      if(!on)mark.setAttribute('tabindex','-1');
      map.plane.append(mark);
    });
  });
  rail.append(info);
  select(boards[0]);
  mountAtlas(map,rail);
  return true;
}


function mercenaryAtlas() {
  const plan=variant().source?.mercenary, catalog=build.mercenaryCatalog??artMeta.mercenaryCatalog;
  const member=key=>{
    const row=catalog?.members?.find(m=>m.key===key);
    if(!gameText || !row)return row;
    return {...localized('mercenary',key,row),
      nodes:row.nodes?.map(n=>({...n,skill:localized('mercenary',n.key,n.skill)}))};
  };
  const hired=member(plan?.primary);
  $('slots').replaceChildren();
  $('detail-host').replaceChildren();
  $('slots').parentElement.hidden=true;
  $('context-hint').textContent='';
  if(!hired?.nodes?.length){
    $('empty').hidden=false;
    const support=member(plan?.reinforcement);
    $('empty').textContent=plan?.primary?'当前佣兵未匹配到技能目录，请刷新攻略。':
      support?'未配置雇佣兵，已配置援军「'+support.name+'」。':emptyText('merc');
    updateGuidance();
    return;
  }
  const nodes=hired.nodes;
  const spent=Object.entries(plan.spentMap||{}).filter(([,v])=>v!==0);
  const picks=nodes.filter(n=>plan.spentMap?.[n.key]>0);
  const valid=spent.length===picks.length && picks.every(n=>{
    const rank=plan.spentMap[n.key];
    const before=picks.reduce((sum,p)=>sum+(!p.no_interact&&p.section<n.section?plan.spentMap[p.key]:0),0);
    return Number.isInteger(rank) && rank<=n.total_rank && before>=n.global_req &&
      (!n.pre_req?.length||picks.some(p=>n.pre_req.includes(p.id))) &&
      !picks.some(p=>n.choice?.includes(p.id));
  });
  const on=n=>valid&&picks.includes(n);
  const points=nodes.map(n=>[n.left,n.top]);
  const map={frame:node('div','','atlas-view merc-field'),plane:vector('g')};
  const svg=vector('svg',{'aria-label':hired.name+' · 佣兵技能树',
    viewBox:pointBounds(points,72).join(' '),preserveAspectRatio:'xMidYMid meet'});
  svg.append(map.plane);
  map.frame.append(svg);
  const rail=node('div','','atlas-side'),focus=node('div','','merc-detail');
  function portrait(m,role){
    const head=node('div','','art-heading');
    head.append(art('merc-'+m.key.replace(/^Mercenary_/,''),'ability'),node('h3',m.name));
    rail.append(node('small',role+' · '+m.typeName),head);
  }
  portrait(hired,'雇佣');
  if(!build.mercenaryCatalog)rail.append(node('small','使用内置佣兵目录'));
  $('context-hint').textContent=valid?hired.name+' · 已选 '+picks.length+' 个节点':'佣兵加点存在冲突，已隐藏路线';
  const support=member(plan.reinforcement);
  const assist=support?.nodes.find(n=>n.key===plan.skill && n.skill.active && !n.no_interact);
  const description=n=>{
    if(n.skill.desc)return readable([].concat(n.skill.desc).join('\n'));
    const meta=artMeta.merc?.[n.key];
    return meta?.id===n.skill.id ? meta.desc : '';
  };
  if(assist && support!==hired){
    portrait(support,'援军');
    const trigger=localized('mercenary',plan.opportunity,catalog.opportunities.find(o=>o.key===plan.opportunity));
    const help=action(assist.skill.name,()=>inspect(assist,'援军技能'),'board-jump');
    help.prepend(art('merc-'+assist.skill.icon,'ability'));
    hoverCard(help,assist.skill.name,'援军技能',description(assist),'merc-'+assist.skill.icon);
    rail.append(help,node('p',trigger?readable(trigger.desc):plan.opportunity?'触发条件未匹配':'攻略未指定触发条件'));
  }else rail.append(node('p',plan.reinforcement||plan.skill?'援军配置未匹配':'攻略未配置援军'));
  rail.append(focus);
  const marks=new Map();
  function inspect(n,status){
    for(const [id,el] of marks)el.classList.toggle('focused',id===n.key);
    focus.replaceChildren(node('h4',status),node('h3',n.skill.name),node('p',description(n)));
  }
  const root=nodes.find(n=>n.no_interact);
  for(const n of nodes){
    const parents=n.pre_req?.length?n.pre_req:n.section===1 && root?[root.id]:[];
    for(const id of parents){
      const p=nodes.find(v=>v.id===id);
      if(p)map.plane.append(vector('line',{x1:p.left,y1:p.top,x2:n.left,y2:n.top,class:on(n)&&on(p)?'route':'merc-wire'}));
    }
  }
  for(const n of nodes){
    const status=on(n)?'攻略等级 '+plan.spentMap[n.key]+' / '+n.total_rank:valid?'攻略未选':'未确认';
    const mark=vector('g',{class:'talent merc-node'+(on(n)?' chosen':''),transform:'translate('+n.left+' '+n.top+')'});
    mark.setAttribute('data-key',n.key);
    const rim=n.no_interact?'mercHub':(n.skill.active?'merc':'round')+(on(n)?'On':'');
    const side=n.no_interact?106:n.skill.active?86:64;
    const icon='merc-'+n.skill.icon;
    mark.append(sprite('rim-'+rim,side),sprite(icon,side*.64));
    interactiveMark(mark,n.skill.name+' · '+status,()=>inspect(n,status));
    hoverCard(mark,n.skill.name,status,description(n),icon);
    marks.set(n.key,mark);
    map.plane.append(mark);
  }
  mountAtlas(map,rail);
  marks.get((picks.find(n=>n.skill.active)||root||nodes[0]).key).onclick();
  updateGuidance();
}

let comparing = false;
function gearMode(compare) {
  if(detail.dataset.grade){detail.remove();choices.gear=-1;choices.inlay=undefined;}
  comparing = compare;
  $('reader').dataset.mode = compare ? 'compare' : 'overview';
  $('overview').setAttribute('aria-pressed',String(!compare));
  $('compare').setAttribute('aria-pressed',String(compare));
}
$('overview').onclick = ()=>gearMode(false);
$('compare').onclick = ()=>gearMode(true);
function browse(page) {
  detail.remove();
  popover.remove();
  category = page;
  if(page!=='gear'&&$('talisman'))$('talisman').hidden=true;
  const entries = items(page);
  $('gear-modes').hidden = page!=='gear' || !entries.length;
  gearMode(page==='gear' && !entries.length ? false : comparing);
  for (const tab of tabs) {
    const active = tab.dataset.page === page;
    tab.setAttribute('aria-selected',String(active));
    tab.tabIndex = active ? 0 : -1;
  }
  $('reader').setAttribute('aria-labelledby','tab-' + page);
  $('list-title').textContent = pages[page].title;
  const hint = page === 'skills' && classHints[variantIndex];
  $('class-hint').hidden = !hint;
  $('class-hint').textContent = hint ? '攻略目标 · ' + hint : '';
  $('context-hint').textContent = {gear:gearHint(),skills:'金框 · 技能　青色或绿色轮廓 · 分支',boards:'金色 · 节点　紫色 · 雕文　青色 · 接门',warplan:'与游戏右侧页签顺序一致 · 图中为最终目标点数'}[page];
  $('empty').hidden = entries.length > 0;
  $('empty').textContent = entries.length ? '' : emptyText(page);
  if (!entries.length) $('context-hint').textContent='';
  if (page==='boards' && variant().paragonPartial) $('context-hint').textContent=partialBoardText();
  if (page === 'skills' && variant().unmatched) $('context-hint').textContent += ' · ' + variant().unmatched + ' 个节点未匹配';
  treeResize?.disconnect();
  $('atlas').hidden=true;
  $('atlas').replaceChildren();
  if ($('slots').parentElement) $('slots').parentElement.hidden=!entries.length && !(page==='gear' && talismanModel(variant(),build));
  if(page==='merc')return mercenaryAtlas();
  if(page==='boards'&&boardAtlas(entries)){
    $('list-title').textContent='巅峰盘';
    $('context-hint').textContent='攻略路线 · '+entries.reduce((n,b)=>n+b.selected.length,0)+' 个节点　选择盘名放大';
    return;
  }
  if (page==='skills' && skillTree(entries)) {
    $('list-title').textContent='技能树';
    $('context-hint').textContent='攻略目标 · '+entries.length+' 个节点　滚轮缩放，拖动平移'+(variant().unmatched?'　'+variant().unmatched+' 未匹配':'');
    return;
  }
  const rows = entries.map((item,index)=>{
    const row = document.createElement('div'), button = document.createElement('button');
    const [label,name] = rowText(item,index);
    button.className = 'slot';
    if (page==='warplan' && warPlan(item)) button.className += ' has-plan';
    if (page==='gear') {
      gearCard(row,button,item,index);
    }
    else if(page==='warplan'){
      const heading=node('span','','war-heading');
      heading.append(art('war-'+item.icon,'branch-icon'),node('span',name,'slot-name'),node('span',label,'slot-place'));
      button.append(heading);
      warMap(item,warPlan(item)||{},button,true);
    }
    else button.append(node('span',label,'slot-place'),node('span',name,'slot-name'),document.createElement('i'));
    if(page!=='gear')button.onclick = () => {
      choices[page] = index === choices[page] && (page==='gear'||!wide.matches) ? -1 : index;
      renderDetail();
    };
    button.onkeydown = event => {
      const step = page==='warplan' && wide.matches ?
        {ArrowUp:-3,ArrowDown:3,ArrowLeft:-1,ArrowRight:1}[event.key] : {ArrowUp:-1,ArrowDown:1}[event.key];
      if (!step) return;
      event.preventDefault();
      choices.inlay=undefined;
      choices[page] = (index + step + entries.length) % entries.length;
      $('slots').children[choices[page]].firstElementChild.focus();
      renderDetail();
    };
    if (page!=='gear') row.append(button);
    return row;
  });
  $('detail-host').replaceChildren();
  if(page==='gear')placeWeapons(rows,entries);
  $('slots').replaceChildren(...rows);
  talismanPanel();
  $('slots').scrollTop = 0;
  renderDetail();
}
function selected(i) {
  if (!build.variants[i]) return;
  variantIndex = i;
  refreshTargetCards();
  const card = cards.find(c=>c.id===build.bd);
  if (card && (build.source?.issues?.length===0 || !card.complete)) {
    card.variant = i;
    card.name = variant().name;
    drawShelf();
  }
  choices = {gear:-1,skills:0,boards:0,warplan:category==='warplan' ? choices.warplan ?? 0 : Math.max(0,warBranches.findIndex(b=>warPlan(b)))};
  $('variants').value = String(i);
  for (const tab of tabs) {
    const page = tab.dataset.page;
    const count=page==='warplan'?warBranches.filter(b=>warPlan(b)).length:items(page).length;
    const empty=count===0 && emptyText(page)===pages[page].empty;
    tab.querySelector('small').textContent = empty ? '未配置' :
      page==='gear' && !count && talismanModel(variant(),build) ? '护身符栏' :
      page==='warplan' && warBranches.length ? count+' / '+warBranches.length : count+' '+pages[page].unit;
  }
  browse(category);
}
function show(b,i,key,cached,backup,hints=[],plans={}) {
  classHints = hints;
  $('reading').scrollTop = 0;
  drawer(false);
  const moveFocus = $('importer').contains(document.activeElement) || $('offer').contains(document.activeElement);
  $('offer').hidden = true;
  offerTicket = null;
  build = b;
  tint($('reading'),b.class);
  $('reader').style?.setProperty('--portrait','url("'+artUrl('portrait-'+b.class)+'")');
  $('reader').style?.setProperty('--class-bg','url("'+artUrl('bg-'+b.class)+'")');
  buildKey = key;
  warBranches = warOrder.flatMap(key=>{
    const branch = b.warplanCatalog?.find?.(entry=>entry?.key===key);
    return branch && Array.isArray(plans[key]) ? [{...branch,plans:plans[key]}] : [];
  });
  choices = {};
  category = Object.keys(pages).find(page => page==='gear' ? gearRows(b.variants[i]).length : page==='merc' ? b.variants[i].source?.mercenary?.primary : page==='warplan' ?
    warBranches.some(branch=>warPlan(branch,i)) : b.variants[i][pages[page].key]?.length) || 'gear';
  $('active').hidden = $('library').hidden = $('history').hidden = $('highlight').hidden = false;
  $('welcome').hidden = true;
  $('entry').value = b.source?.url||b.bd;
  const source = b.source;
  $('open-source').hidden=false;
  $('open-article').hidden=!source?.articleUrl;
  $('source').textContent = [classes[b.class] || b.class,!source?.url&&b.bd,source?.season != null ? 'S' + source.season : '',source?.channel].filter(Boolean).join(' · ');
  $('snapshot').hidden = false;
  $('snapshot-info').textContent = source ? (cached ? '本机缓存' : source.platform||'暗黑核') + ' · 修订 ' + source.revision : '旧版缓存 · 来源修订未知';
  const issues = source?.issues || [];
  $('import-issues').hidden = !issues.length;
  $('import-issues').open = false;
  $('issue-count').textContent = '部分导入 · 查看 ' + issues.length + ' 项未确认内容';
  $('issue-list').replaceChildren(...issues.map(issue => node('li',issue)));
  const canRestore = !!b.bd && backup === b.bd;
  $('restore').hidden = !canRestore;
  $('restore').textContent = canRestore ? '恢复本攻略完整版本' : '';
  const title = b.title || b.bd;
  const {heading,credit} = splitTitle(title);
  $('headline').textContent = heading;
  if (credit) $('source').textContent += '  /  ' + credit;
  $('refresh').title = $('snapshot-info').textContent;
  guidanceStatus = '配装已载入，正在连接识别引擎…';
  $('variants').replaceChildren(...b.variants.map((v,index)=>new Option(planName(v.name,index),index)));
  feedback('导入后自动保存到本机，可随时切回其他攻略。',false);
  selected(i);
  editor(false);
  connecting();
  if (moveFocus) $('variants').focus();
}
function closeItem(){
  if(category!=='gear'||!detail.isConnected)return;
  const close=detail.querySelector('.dismiss-piece');
  if(close)close.click();else renderDetail();
}
document.addEventListener?.('keydown',e=>{if(e.key==='Escape')closeItem();});
document.addEventListener?.('pointerdown',e=>{
  if(category==='gear'&&detail.isConnected&&!detail.contains(e.target)&&!e.target.closest('.piece .slot,.piece .inlay,#talisman button')){
    choices.gear=-1;choices.inlay=undefined;
    renderDetail();
  }
});
window.addEventListener?.('resize',closeItem);
tabs.forEach((tab,index)=>{
  tab.onclick = ()=>browse(tab.dataset.page);
  tab.onkeydown = event => {
    let next = {ArrowLeft:(index+tabs.length-1)%tabs.length,ArrowRight:(index+1)%tabs.length,Home:0,End:tabs.length-1}[event.key];
    if (next == null) return;
    event.preventDefault();
    tabs[next].focus();
    browse(tabs[next].dataset.page);
  };
});
wide.addEventListener('change',()=>{
  if (!build || !$('atlas').hidden) return;
  if (category!=='gear' && wide.matches && choices[category] < 0) choices[category] = 0;
  renderDetail();
});
$('variants').onchange = event => {
  const requested = Number(event.target.value);
  $('variants').value = String(variantIndex);
  send({variant:requested,build_key:buildKey});
};
$('recover').onclick = () => send({variant:variantIndex,build_key:buildKey});
let updateAction = 'check';
function updateStatus({state,message}) {
  const button = $('update-btn'), status = $('update-message');
  button.hidden = state === 'disabled';
  button.disabled = state === 'progress';
  updateAction = state === 'available' ? 'install' : 'check';
  button.textContent = state === 'available' ? '更新并重启' : state === 'progress' ? '正在更新' : '检查更新';
  status.hidden = state === 'disabled';
  status.textContent = ({available:'发现新版 ' + message, current:'已是最新版本 ' + message,
    progress:'正在下载并验证更新 ' + message, error:'更新失败，可重新检查。' + message})[state] || '';
}
$('update-btn').onclick = () => {
  $('update-btn').disabled = true;
  $('update-message').hidden = false;
  $('update-message').textContent = updateAction === 'install' ? '正在准备更新…' : '正在检查更新…';
  send({update:updateAction});
};
$('settings-btn').onclick = () => $('settings').showModal();
const detailsCheck = $('always-show-details');
function gearHint() {
  return detailsCheck.checked ? 'Alt 切换同部位目标，装备词条对照自动展开' : 'Alt 切换同部位目标，F8 展开装备词条对照';
}
const diagnosticsCheck = $('diagnostics-enabled');
const diagnosticsLimit = $('diagnostics-max-mb');
const miniMapCheck = $('hellwyrm-minimap');
const worldMapCheck = $('hellwyrm-world');
const settingsInputs = [detailsCheck, miniMapCheck, worldMapCheck, diagnosticsCheck, diagnosticsLimit];
function diagnosticsSettings({enabled, maxMb, path, error, alwaysShowDetails = true, hellwyrmAvailable = false, hellwyrmMinimap = true, hellwyrmWorld = true}) {
  $('hellwyrm-options').disabled = !hellwyrmAvailable;
  $('hellwyrm-unavailable').hidden = hellwyrmAvailable;
  $('hellwyrm-help').hidden = !hellwyrmAvailable;
  miniMapCheck.checked = hellwyrmMinimap;
  worldMapCheck.checked = hellwyrmWorld;
  detailsCheck.checked = alwaysShowDetails;
  if (category === 'gear') $('context-hint').textContent = !build || items('gear').length ? gearHint() : '';
  const feedback = $('settings-feedback');
  diagnosticsCheck.checked = enabled;
  diagnosticsLimit.value = String(maxMb);
  for (const input of settingsInputs) input.disabled = false;
  $('diagnostics-log-path').textContent = path;
  feedback.textContent = error || '';
  feedback.hidden = !error;
}
function saveSettings(change) {
  for (const input of settingsInputs) input.disabled = true;
  send(change);
}
miniMapCheck.onchange = () => saveSettings({hellwyrm_minimap:miniMapCheck.checked});
worldMapCheck.onchange = () => saveSettings({hellwyrm_world:worldMapCheck.checked});
detailsCheck.onchange = () => saveSettings({always_show_affix_details:detailsCheck.checked});
diagnosticsCheck.onchange = () => saveSettings({perf_telemetry:diagnosticsCheck.checked});
diagnosticsLimit.onchange = () => saveSettings({diagnostics_max_mb:Number(diagnosticsLimit.value)});
const bossLead = $('boss-lead'), bossSound = $('boss-sound'), bossPinned = $('boss-pinned');
let bossScheduleKey = '';
function bossSettings(lead, sound, error, pinned = false) {
  bossLead.value = String(lead);
  bossSound.checked = sound;
  bossPinned.checked = pinned;
  bossLead.disabled = bossPinned.disabled = false;
  bossSound.disabled = !lead;
  $('boss-error').hidden = !error;
}
function bossTick(now, next, period, target, preview) {
  const pad = n => String(n).padStart(2,'0');
  const left = next - now;
  const clock = [Math.floor(left/3600),Math.floor(left/60)%60,left%60].map(pad).join(':');
  const alert = preview ? '提醒预览' : target && target <= now ? '预计已刷新' : '';
  $('boss-btn').dataset.alert = String(Boolean(preview || target));
  $('boss-clock').textContent = alert || clock;
  $('boss-time').textContent = clock;
  const lead = Number(bossLead.value);
  const advance = lead === 60 ? '1 小时' : lead + ' 分钟';
  const status = alert || (target ? '即将刷新，请查看游戏地图' :
    lead ? '提前 ' + advance + '提醒' : '提前提醒已关闭');
  if ($('boss-status').textContent !== status) $('boss-status').textContent = status;
  const local = new Date(now*1000);
  const key = [next, local.toDateString(), local.getTimezoneOffset()].join('/');
  if (key === bossScheduleKey) return;
  bossScheduleKey = key;
  const days = [];
  for (let i=0;i<4;i++) {
    const date = new Date((next+i*period)*1000);
    const day = date.toDateString() === local.toDateString() ? '今天' : '明天';
    const time = pad(date.getHours()) + ':' + pad(date.getMinutes());
    if (!i) $('boss-next').textContent = '下场预计 · ' + day + ' ' + time;
    else {
      const item = node('span',day);
      item.append(node('strong',time));
      days.push(item);
    }
  }
  $('boss-list').replaceChildren(...days);
}
$('boss-btn').onclick = () => $('boss-dialog').showModal();
bossLead.onchange = bossSound.onchange = bossPinned.onchange = () => {
  bossLead.disabled = bossSound.disabled = bossPinned.disabled = true;
  send({boss:{lead:Number(bossLead.value),sound:bossSound.checked,pinned:bossPinned.checked}});
};
$('boss-preview').onclick = () => send({boss:'preview'});
send({ready:true});

// Client UIFontIcons names map to the same packed artwork as equipment cards.
// Number colours below are visual examples, never predicates for item state.
function openGearLegend() {
  const text=(zh,en)=>gameText?en:zh;
  const groups=[
    ['词缀标记','Affix icons',[
      ['bullet','普通词缀','Regular affix','空心菱形'],
      ['greater','强效词缀','Greater affix','太古 红白星 GA'],
      ['masterwork','精造词缀','Masterworked affix','蓝紫菱形'],
      ['enhanced','精造＋强效','Masterworked greater affix','太古 橙星 GA'],
      ['temper-greater','回火＋强效','Tempered greater affix','太古 红白星 GA'],
      ['reroll','附魔重洗','Enchanted affix','蓝色循环箭头 reroll'],
      ['transfiguration','嬗变词缀','Transfigured affix','骰子'],
      ['temper','回火标记','Tempered affix'],
    ]],
    ['回火类别','Tempering categories',[
      ['temper-offensive','进攻回火','Offensive temper','攻击 斧头'],
      ['temper-defensive','防御回火','Defensive temper','盾牌'],
      ['temper-resource','资源回火','Resource temper','火焰'],
      ['temper-mobility','移动回火','Mobility temper','机动 翅膀'],
      ['temper-utility','通用回火','Utility temper','辅助'],
      ['temper-weapon','武器回火','Weapon temper','双剑'],
    ]],
    ['威能标记','Power icons',[
      ['legendary','传奇威能','Legendary power','金星'],
      ['unique','暗金威能','Unique power','星形'],
      ['mythic','神话威能','Mythic power','紫星'],
    ]],
    ['数值颜色 · 游戏截图示例','Value colours · observed examples',[
      ['#e1dfda','灰白 · 基础或未确认','Off-white · base or unknown'],
      ['#8b8bf6','蓝紫 · 品质 25','Blue-violet · quality 25'],
      ['#f98f0a','橙色 · 品质 25 的精造词缀','Orange · quality 25, masterworked'],
      ['#edef13','黄色 · 嬗变加品质的普通数值','Yellow · quality bonus','金色 品质 25 嬗变 quality transfigured'],
      ['#e0a8f0','浅紫 · 嬗变加品质的精造目标','Lilac · quality bonus, masterworked','紫色 精造 品质 25 嬗变 quality transfigured'],
    ]],
  ];
  const search=$('legend-search'), results=$('legend-results');
  $('legend-title').textContent=text('装备图标与颜色','Item icons and colours');
  $('legend-close').textContent=text('关闭','Close');
  search.placeholder=text('搜索名称、颜色或形状，如「太古」「盾牌」「紫色」','Search in English or Chinese, e.g. greater, temper, orange');
  search.setAttribute('aria-label',text('查询装备标记','Search item markings'));
  $('legend-note').textContent=text(
    '图标取自游戏客户端。强效与强效回火的星形图标相似，需结合回火信息判断。总品质与精造 25 加嬗变品质相符，且精造目标明确时，目标数值显示浅紫，其余强化数值显示黄色。仅凭品质无法确认，资料不全时保留中性色。',
    'Icons come from the game client. Greater and tempered greater stars look alike. Check tempering details. When total quality matches 25 plus a valid transfiguration bonus, the identified masterworked roll is lilac and other enhanced rolls are yellow. Total quality alone is insufficient. Missing data stays neutral.');
  function render() {
    const terms=search.value.toLowerCase().replace(/([红黄蓝紫白橙])色/g,'$1').trim().split(/[\s＋+]+/);
    results.replaceChildren();
    for(const [zh,en,rows] of groups) {
      const list=node('ul','');
      for(const [key,cn,name,aliases=''] of rows) {
        const keywords=[zh,en,cn.replace('＋',''),name,aliases].join(' ').toLowerCase();
        if(!terms.every(term=>keywords.includes(term)))continue;
        const entry=node('li','');
        if(key.startsWith('#')) {
          const sample=node('strong','12','legend-sample');
          sample.style.color=key;
          entry.append(sample);
        } else entry.append(art('card-'+key,'legend-icon'));
        entry.append(node('span',text(cn,name)));
        list.append(entry);
      }
      if(list.childElementCount)results.append(node('h3',text(zh,en)),list);
    }
    if(!results.childElementCount)results.append(node('p',text('未找到匹配的标记，请换个关键词。','No matches. Try a different term.')));
    results.scrollTop=0;
  }
  search.value='';
  search.oninput=render;
  render();
  $('gear-legend').showModal();
}
$('gear-key').onclick=$('settings-gear-key').onclick=openGearLegend;
