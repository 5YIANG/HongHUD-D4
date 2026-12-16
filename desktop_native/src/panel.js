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
let offerTicket = null;
let category = 'gear';
let guidanceStatus = '';
let choices = {};
const tabs = [...document.querySelectorAll('[role=tab]')];
const pages = {
  gear: {key:'gearAffixes', title:'目标装备', unit:'件', empty:'此方案没有列出目标装备。'},
  skills: {key:'nodes', title:'技能节点', unit:'个节点', empty:'此方案没有可显示的技能节点。'},
  boards: {key:'paragon', title:'巅峰盘顺序', unit:'块', empty:'此方案没有可显示的巅峰盘。'},
  warplan: {title:'战争计划分支',unit:'个分支',empty:'这份攻略未提供战争计划加点。'}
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
function loadCatalogs(meta, catalogs, skills) {
  artMeta = meta;
  trees = catalogs;
  skillBook = new Map(skills.map(skill=>[skill.id,skill]));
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
function seal(key) { return art('class-'+key,'seal'); }

const gearTypes = {头盔:'Helm',胸甲:'ChestArmor',手套:'Gloves',裤子:'Legs',靴子:'Boots',护符:'Amulet',
  戒指一:'Ring',戒指二:'Ring',剑:'Sword',双手剑:'Sword2H',锤:'Mace',双手锤:'Mace2H',斧:'Axe',双手斧:'Axe2H',
  法杖:'Staff',魔杖:'Wand',弓:'Bow',弩:'Crossbow2H',匕首:'Dagger',长柄武器:'Polearm',长杖:'Quarterstaff',
  法器:'Focus',图腾:'DruidOffhand',镰刀:'Scythe',双手镰刀:'Scythe2H',连枷:'Flail',盾牌:'Shield',剑刃戟:'Glaive'};
function sourceItem(item) {
  const matches = Object.values(variant().source?.gear||{}).filter(g=>g?.name===item.name);
  // Ambiguous old imports cannot safely assign a socket or an aspect to a hand.
  return matches.length===1 ? matches[0] : null;
}
function equipmentMark(item) {
  const source = sourceItem(item), icon = artMeta.unique?.[source?.key];
  const image = art(icon ? 'uniqueItem-'+icon : 'item-'+gearTypes[item.slot],'equipment-mark');
  image.title = icon ? item.name : item.slot+' · 部位图标';
  return image;
}
function readable(text) {
  return String(text||'').replace(/\{icon:bullet[^}]*\}/g,'• ').replace(/\{\/?(?:c(?:_\w+)?|u|b|i)\}/g,'').trim();
}
function gearFacts(item) {
  const src = sourceItem(item);
  if (!src) return;
  const effect = Object.values(build.gearEffects || {}).map(group=>group?.[src.key]).find(e=>e?.name===item.name);
  const desc = readable(effect?.affixesDesc);
  if (desc && !desc.includes('{')) detail.append(node('h4','装备效果'),node('p',desc));
  if (src.sockets?.length) {
    detail.append(node('h4','镶嵌'));
    for (const s of src.sockets) {
      const group = s?.type==='rune' ? 'runes' : 'gems';
      const info = build.gearSockets?.[group]?.find(g=>g.key===s?.key && g.icon===s.icon);
      const line = node('div','','socket');
      if (info) line.append(art(s.type+'-'+info.icon,'socket-art'));
      line.append(node('span',info?.name || '未确认'));
      detail.append(line);
    }
  }
}
function affixBox(name) {
  const key = name.replace(/（回火）$/, '');
  const label = node('label','','core-affix'+(key===name?'':' temper'));
  const box = document.createElement('input');
  box.type = 'checkbox';
  box.checked = (build.coreAffixes || []).includes(key);
  const bd = build.bd, build_key = buildKey;
  box.onchange = () => send({core_affix:key,checked:box.checked,bd,build_key});
  label.append(box,document.createTextNode(name));
  return label;
}
function gearCard(row,button,item) {
  const column = ['头盔','胸甲','手套','裤子'].includes(item.slot) ? 'armor' :
    ['靴子','护符','戒指一','戒指二'].includes(item.slot) ? 'jewel' : 'weapon';
  row.className = 'piece '+column;
  button.append(equipmentMark(item),node('span',item.slot,'slot-place'),node('span',item.name,'slot-name'));
  row.append(button);
  for (const name of item.labels||[]) row.append(affixBox(name));
  if (item.unresolved) row.append(node('small',item.unresolved+' 条待确认'));
}
function emblem() {
  const badge = node('div','','emblem');
  badge.append(seal(build.class),node('h3',classes[build.class]||build.class),node('p','选择装备查看详情'));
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
function drawShelf() {
  const klass = $('guide-class').value;
  const query = $('guide-search').value.trim().toLowerCase();
  const list = $('guide-list');
  const shown = cards.filter(c=>(!klass || c.class===klass) && (!onlyStars || c.starred) &&
    [c.title,c.id,c.name,c.season && 'S'+c.season,classes[c.class],c.class].some(v=>String(v||'').toLowerCase().includes(query)));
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
    // Group headings only earn their space once the list is long enough to scan.
    if (shown.length > 3) rows.push(node('h3',(starred?'我的收藏':'最近使用')+'  ·  '+group.length));
    for (const c of group) {
      const active = c.id === build?.bd;
      const row = node('div','','shelf-row');
      const open = node('button','','guide-open');
      const title = c.title || c.id;
      const label = classes[c.class] || c.class || '未知职业';
      row.dataset.active = String(active);
      row.dataset.pending = String(c.id === openingId);
      open.title = title+' · '+c.id+' · '+planName(c.name||'',c.variant);
      if (active) open.setAttribute('aria-current','true');
      const info = node('span','','guide-info');
      const {heading,credit} = splitTitle(title);
      const meta = [label, c.id, '第 '+(c.variant+1)+' 套', !c.complete && '部分', credit];
      open.setAttribute('aria-label',open.title);
      info.append(node('b',heading),node('small',meta.filter(Boolean).join(' · ')));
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
      row.append(open,action);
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
  if (!cards.some(c=>c.id!==build?.bd)) managing = false;
  const select = $('guide-class'), previous = select.value;
  const keys = [...new Set(cards.map(c=>c.class).filter(Boolean))];
  select.replaceChildren(new Option('全部职业',''),...keys.map(k=>new Option(classes[k] || k,k)));
  if (keys.includes(previous)) select.value = previous;
  $('shelf-error').textContent = error || '';
  $('shelf-error').hidden = !error;
  drawShelf();
}
$('guide-search').oninput = $('guide-class').onchange = drawShelf;
$('only-stars').onclick = ()=>{onlyStars = !onlyStars; drawShelf();};
$('manage').onclick = ()=>{managing = !managing; drawShelf();};
$('clear-filters').onclick = ()=>{
  onlyStars = false;
  $('guide-class').value = $('guide-search').value = '';
  drawShelf();
};
$('shelf-toggle').onclick = ()=>drawer(true);
$('shelf-close').onclick = $('scrim').onclick = ()=>drawer(false);
$('shelf').onkeydown = e=>{if (e.key==='Escape') {drawer(false);$('shelf-toggle').focus();}};
$('cancel-import').onclick = ()=>editor(false);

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
  $('visibility').textContent = s.visible ? '高亮已开启' : '高亮已隐藏';
  $('highlight').dataset.on = String(s.visible === true);
  $('last-match').textContent = states[s.last_match]?.[1] || '等待首次游戏内识别';
  let [tone, label] = states[s.state] || ['neutral','等待识别游戏画面'];
  if (s.state === stateId.ClassMismatch) {
    tone = 'error';
    label = '职业不符 · 当前' + (classes[s.game_class] || '角色') + ' / 配装' + (classes[build.class] || build.class);
  } else if (!s.visible && s.state === stateId.Idle) {
    label = '识别已暂停 · 按 F9 恢复';
  }
  if (s.state === stateId.WaitingGame && s.last_problem) label += ' · 刚才在游戏中：' + s.last_problem;
  if (s.error || (s.state !== stateId.WaitingGame && s.visible && s.affix_issue)) {
    tone = 'error';
    label = s.error || s.affix_issue;
  }
  guidanceStatus = !s.visible ? '高亮已隐藏，按 F9 恢复。' : tone === 'error' ? label : '';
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
function editor(open, focus = false) {
  $('importer').hidden = !open;
  $('replace').setAttribute('aria-expanded', String(open));
  $('cancel-import').hidden = !build;
  if (open) {drawer(false); $('reading').scrollTop = 0;}
  if (focus) (open ? $('entry') : $('replace')).focus();
}
function feedback(text, busy, error = false) {
  $('form').setAttribute('aria-busy', String(busy));
  $('form').dataset.result = error ? 'error' : '';
  $('go').disabled = busy;
  $('go').textContent = busy ? '正在导入…' : '读取攻略';
  $('cancel-import').disabled = busy;
  $('entry').readOnly = busy;
  $('entry').setAttribute('aria-invalid', String(error));
  $('variants').disabled = busy;
  $('refresh').disabled = $('restore').disabled = $('replace').disabled = busy;
  $('feedback').textContent = text;
  if (error || busy) editor(true);
}
function dismissOffer() {
  offerTicket = null;
  $('offer').hidden = true;
  $('offer-options').replaceChildren();
  $('welcome').hidden = Boolean(build);
  if (!build) {
    $('source').textContent = '暗黑核配装';
    $('headline').textContent = '导入你的配装';
    setEngine('neutral','等待导入配装');
    $('byline').hidden = true;
  }
  feedback('输入暗黑核编号或公开分享链接。',false);
  editor(true,true);
}
function offerPlans(ticket,id,title,names,issues,refresh) {
  offerTicket = ticket;
  feedback('',false);
  $('importer').hidden = true;
  $('offer').hidden = false;
  $('welcome').hidden = true;
  $('refresh').disabled = $('restore').disabled = $('replace').disabled = $('variants').disabled = true;
  if (!build) {
    $('source').textContent = '暗黑核配装 / ' + id;
    $('headline').textContent = title || id;
    setEngine('neutral','等待选择方案');
    $('byline').textContent = '配装已读取，选择方案后开始游戏内高亮。';
  }
  $('offer-title').textContent = id + ' · 选择要使用的方案';
  let note = build ? '选定后替换当前配装，返回可继续使用原方案。' : '这份攻略包含 ' + names.length + ' 套方案。按角色的养成阶段选择，之后可随时切换。';
  if (refresh) note = '刷新后方案内容或顺序可能变化，请重新确认。' + note;
  if (issues.length) note = '部分导入 · ' + issues[0] + (issues.length > 1 ? ' 等 ' + issues.length + ' 项' : '') + '。' + note;
  $('offer-note').textContent = note;
  $('offer-options').replaceChildren(...names.map((name,i)=>{
    const button = node('button',planName(name,i));
    button.onclick = ()=>send({offer_ticket:ticket,choose_index:i});
    return button;
  }));
  $('offer-title').focus();
}
$('offer-back').onclick = ()=>send({offer_ticket:offerTicket});
$('offer').onkeydown = e=>{if(e.key==='Escape') $('offer-back').click();};
function variant() { return build.variants[variantIndex]; }
function planName(name,index) {
  return name === '方案 ' + (index + 1) ? name : '第 ' + (index + 1) + ' 套 · ' + name;
}
function emptyText(page) {
  if (page==='warplan' && (Object.keys(variant().source?.warplan || {}).length || build.warplanCatalog?.length) && !warBranches.length)
    return '战争计划目录未能读取，请刷新配装。';
  if (!build.source || build.source.issues?.length) return '本次未读到可展示的' + pages[page].title + '，请核对攻略或刷新配装。';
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
    const meta=artMeta.war?.[branch.key+'/'+n.id];
    info.textContent = n.name+' · '+(plan[n.id] ? '攻略 '+plan[n.id]+' 点' : '攻略未选')+
      ' · 上限 '+n.ranks+' 点'+(n.type==='choice' ? ' · 选择节点' : '')+
      (meta?.name===n.name && meta.icon===n.icon?'\n'+readable(meta.desc):'');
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
      const size=root?140:choice?106:120;
      group.append(tile('frames',450,1750,root?140:rank?size*2:0,root?0:choice?1452:1332,size,diamond?78:67));
      group.append(sprite('war-'+icon,diamond?36:42));
    }
    if(rank){
      group.append(svg('rect',{x:3,y:6,width:37,height:36,rx:6}),vtext(21,23,rank));
    }else if(root&&!icon)group.append(vtext(0,0,'起'));
    if (mini||root) continue;
    const title = svg('title',{});
    title.textContent = n.name+(rank ? ' · '+rank+' 点' : ' · 攻略未选');
    group.append(title);
    group.onpointerenter = group.onclick = ()=>highlight(n);
    parts.set(n.id,[group]);
    if (!rank) continue;
    const button = node('button','','plan-node');
    const label=node('span',n.name);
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

function items(page) { return page==='warplan' ? warBranches : variant()[pages[page].key] || []; }
function boardName(id) { return build.paragonBoards?.[id]?.name || id; }
function skillName(item) {
  if (item.kind !== 'minor' && item.kind !== 'major') return item.name;
  const base = items('skills').find(n => n.kind === 'skill' && n.name === item.name);
  const kind = item.kind === 'minor' ? '次级分支' : '主要分支';
  const dx = item.x - base?.x, dy = item.y - base?.y;
  if (!Number.isFinite(dx + dy) || (!dx && !dy)) return item.name + ' · ' + kind + ' #' + item.id;
  const direction = ['右','右下','下','左下','左','左上','上','右上'][(Math.round(Math.atan2(dy,dx) / (Math.PI/4)) + 8) % 8];
  return item.name + ' · ' + direction + '侧' + kind;
}
function rowText(item, index) {
  if (category === 'gear') return [item.slot, item.name];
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
    label.firstElementChild.checked = keys.includes(label.textContent.replace(/（回火）$/, ''));
  }
}
function boardDetail(board, index) {
  const boards = items('boards');
  const links = [];
  const line = (from, to, dir) => {
    if (!Array.isArray(dir) || !gates[dir.join(',')]) return;
    const opposite = dir.map(n=>-n);
    links.push(boardName(from) + ' ' + gates[dir.join(',')] + ' → ' + boardName(to) + ' ' + gates[opposite.join(',')]);
  };
  if (board.connection) line(board.connection.parent,board.id,board.connection.direction);
  for (const child of boards) {
    if (child.connection?.parent === board.id) line(board.id,child.id,child.connection.direction);
  }
  const glyphs = (board.glyphs || []).map(g=>g.name + (g.rank == null ? '' : ' · 等级 ' + g.rank));
  detail.append(node('p',(board.selected?.length || 0) + ' 个已选节点' + (index === 0 && variant().paragonTopologyComplete ? ' · 起始盘' : '')));
  boardMap(board);
  addFacts('雕文',glyphs.length ? glyphs : ['攻略未标注雕文']);
  addFacts('接门',links.length ? links : ['暂无已确认的连接']);
  if (variant().paragonTopologyComplete === false) detail.append(node('p','部分盘面连接尚未确认。'));
}
function renderDetail() {
  updateGuidance();
  const index = choices[category];
  const item = items(category)[index];
  detail.remove();
  const rows = $('slots').children;
  for (let i=0; i<rows.length; i++) {
    const button = rows[i].firstElementChild;
    button.setAttribute('aria-expanded', String(i === index));
    if (i === index) button.setAttribute('aria-controls',detail.id);
    else button.removeAttribute('aria-controls');
  }
  if (category==='gear') {
    const host = $('detail-host');
    host.replaceChildren();
    if (!item && rows.length) host.append(emblem());
  }
  if (!item) return;
  const [label,name] = rowText(item,index);
  detail.replaceChildren();
  if (category==='gear') {
    const close = node('button','×','dismiss-piece');
    close.setAttribute('aria-label','返回职业徽章');
    close.onclick = ()=>{choices.gear = -1; renderDetail(); rows[index].firstElementChild.focus();};
    detail.append(close,equipmentMark(item));
  }
  if (category!=='warplan') detail.append(node('span',category === 'gear' ? label : pages[category].title,'detail-label'));
  detail.append(node('h3',name));
  if (category === 'gear') {
    if (item.labels?.length) {
      detail.append(node('h4','目标词条'),node('p','勾选后，整套配装中的同名词条将以金色高亮。'));
      for (const name of item.labels) detail.append(affixBox(name));
    }
    else if (!item.unresolved) detail.append(node('p',build.source?.issues.length === 0 ? '攻略未列出目标词条。' : '本次未读到目标词条。'));
    gearFacts(item);
    if (item.unresolved) detail.append(node('p','另有 ' + item.unresolved + ' 条词条尚未解析。'));
  } else if (category === 'skills') {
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
// Native planner sprite sheets, cropped in SVG without resampling the source files.
function tile(key,w,h,x,y,side,size) {
  const frame=vector('svg',{x:-size/2,y:-size/2,width:size,height:size,viewBox:[x,y,side,side].join(' '),overflow:'hidden'});
  frame.append(vector('image',{width:w,height:h,href:artUrl(key)}));
  return frame;
}
function action(text,handler,cls='map-action') {
  const b=node('button',text,cls);
  b.onclick=handler;
  return b;
}
function interactiveMark(group,label,handler) {
  const title=vector('title');
  title.textContent=label;
  group.append(title);
  group.setAttribute('aria-label',label);
  group.setAttribute('role','button');
  group.setAttribute('tabindex',0);
  group.onclick=handler;
  group.onkeydown=e=>{
    if(e.key==='Enter'||e.key===' '){e.preventDefault();handler();}
  };
}
function viewport(bounds,caption) {
  const [l,t,width,height]=bounds;
  const frame=node('div','','atlas-view');
  const svg=vector('svg',{'aria-label':caption,tabindex:0});
  const plane=vector('g');
  svg.append(plane);
  const tools=node('div','','map-tools');
  frame.append(svg,tools);
  let x,y,w,h,drag;
  function set(cx,cy,sw,sh) {
    w=sw; h=sh;
    x=Math.max(l,Math.min(l+width,cx));
    y=Math.max(t,Math.min(t+height,cy));
    svg.setAttribute('viewBox',[x-w/2,y-h/2,w,h].join(' '));
  }
  function reset(){set(l+width/2,t+height/2,width,height);}
  function focus(cx,cy,span){
    const ratio=svg.clientWidth/Math.max(1,svg.clientHeight)||1;
    set(cx,cy,span*Math.max(1,ratio),span*Math.max(1,1/ratio));
  }
  function zoom(factor,px=x,py=y){
    const rect=svg.getBoundingClientRect(),scale=svg.getScreenCTM()?.a;
    if(!scale||!rect.width)return;
    const sw=rect.width/scale,sh=rect.height/scale;
    const k=Math.max(Math.min(width,height)/18/Math.min(sw,sh),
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
  tools.append(action('−',()=>zoom(1.3)),action('全图',reset),action('＋',()=>zoom(.75)));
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
  return r.mod==null?base:base.mods?.find(m=>m.id===r.mod);
}
function skillDescription(info,rank) {
  const def=info?.rankedDesc||info;
  const text=Array.isArray(def?.desc)?def.desc.join('\n'):def?.desc;
  return readable(text).replace(/\{(val\d+)\}/g,(_,key)=>(def?.vals||def)?.[key]?.[rank-1]??'—');
}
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
  const map=viewport(pointBounds(positions,110),'技能树 · 拖动平移，滚轮缩放');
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
    const base=skillBook.get(n.reward.id);
    const head=node('div','','art-heading');
    if(info.icon)head.append(art('skill-'+info.icon,'ability'));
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
      if(meta.icon)b.append(art('skill-'+meta.icon,'ability'));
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
      const icon=hub?build.hubs?.[hubs.indexOf(n)]?.icon:meta.icon;
      const shape=active||major?vector('rect',{x:-r,y:-r,width:size,height:size,rx:7,transform:major?'rotate(45)':''}):vector('circle',{r});
      const side=hub?224:active?120:60;
      const top=hub?(hubs.indexOf(n)===5?988:764):active?1212:major?240:300;
      g.append(shape,tile('frames',450,1750,hub?224:item?side*2:0,top,side,size*1.1));
      if(icon){
        const image=sprite((hub?'hub-':'skill-')+icon,size*(hub ? .61 : major ? .76 : .80));
        if(major)image.style.clipPath='polygon(50% 0,100% 50%,50% 100%,0 50%)';
        g.append(image);
      }
      if(meta)interactiveMark(g,meta.name+' · '+(item?item.points+'/'+item.maxRanks:'攻略未选')+'\n'+
        skillDescription(meta,item?.points||1),()=>pick(n,false));
      if(item){
        const label=item.points+'/'+item.maxRanks;
        g.append(vector('rect',{x:-31,y:r-5,width:62,height:30,rx:5,class:'rank-bg'}),vtext(0,r+10,label,'rank'));
        if(active)g.append(vtext(0,r+46,item.name,'skill-name'));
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
    b.append(node('span',item.name),node('small',item.points+'/'+item.maxRanks));
    nav.append(b);buttons.set(n.reward.id,b);
  }
  mountAtlas(map,rail,nav);
  const first=entries.find(n=>n.kind==='skill' && n.points===n.maxRanks)||entries[0];
  pick(nodes[indexes.get(first.id)]);
  return true;
}

function boardAtlas(boards) {
  if(!boards.length||!variant().paragonTopologyComplete||!artMeta.boards)return false;
  const centers=new Map();
  for(const board of boards){
    const link=board.connection,origin=link?centers.get(link.parent):[0,0];
    if(!origin||!build.paragonBoards?.[board.id]?.cells)return false;
    centers.set(board.id,origin.map((x,i)=>x+460*(link?.direction[i]||0)));
  }
  const map=viewport(pointBounds([...centers.values()],246),'巅峰盘完整连接路线');
  map.frame.classList.add('board-field');
  const rail=node('div','','atlas-side'),info=node('div','','cell-info');
  rail.append(node('h3','巅峰盘 · '+boards.length+' 块'));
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
    const center=centers.get(board.id),[x,y]=center,link=board.connection;
    const cells=build.paragonBoards[board.id].cells,def=artMeta.boards[board.id];
    const pos=k=>coords(center,Math.floor(k/21),k%21,board.rotation);
    const selected=new Set(board.selected.map(([r,c])=>r*21+c));
    if(link){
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
      jump.append(node('span',g.name+(g.rank==null?'':' · Lv.'+g.rank)));
    }
    rail.append(jump);
    map.plane.append(vtext(x-114,y-204,name,'board-label'));
    for(const k of selected){
      if(k%21<20&&selected.has(k+1))edge(pos(k),pos(k+1),'route');
      if(selected.has(k+21))edge(pos(k),pos(k+21),'route');
    }
    cells.forEach((type,k)=>{
      if(!type)return;
      const [cx,cy]=pos(k),on=selected.has(k);
      const g=board.glyphs?.find(a=>a.cell[0]*21+a.cell[1]===k);
      const icon=g&&artMeta.glyphs[build.class]?.[g.name];
      const data=def?.name===boardName(board.id)&&artMeta.cells[def.cells[k]];
      const [column,title,desc]=data||[];
      const label=g?.name||(title&&!title.includes('_')?title:['','普通节点','魔法节点','稀有节点','传奇节点','雕文插槽','接门','起点'][type]);
      const mark=vector('g',{transform:'translate('+cx+' '+cy+')',class:'cell kind-'+type+(on?' chosen':'')});
      const size=type>=4?21:type===3?17:14;
      mark.append(vector('circle',{r:size/2}));
      if(icon)mark.append(sprite('glyph-'+icon,39));
      else if(column>=0)mark.append(tile('tiles',9728,320,column*64,on?(type<=4?type:1)*64:0,64,size));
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


function browse(page) {
  category = page;
  const entries = items(page);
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
  $('empty').textContent = emptyText(page);
  if (page === 'skills' && variant().unmatched) $('context-hint').textContent += ' · ' + variant().unmatched + ' 个节点未匹配';
  $('atlas').hidden=true;
  $('atlas').replaceChildren();
  if ($('slots').parentElement) $('slots').parentElement.hidden=false;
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
    if (page==='gear') gearCard(row,button,item);
    else if(page==='warplan'){
      const heading=node('span','','war-heading');
      heading.append(art('war-'+item.icon,'branch-icon'),node('span',name,'slot-name'),node('span',label,'slot-place'));
      button.append(heading);
      warMap(item,warPlan(item)||{},button,true);
    }
    else button.append(node('span',label,'slot-place'),node('span',name,'slot-name'),document.createElement('i'));
    button.onclick = () => {
      choices[page] = index === choices[page] && (page==='gear'||!wide.matches) ? -1 : index;
      renderDetail();
    };
    button.onkeydown = event => {
      const step = page==='warplan' && wide.matches ?
        {ArrowUp:-3,ArrowDown:3,ArrowLeft:-1,ArrowRight:1}[event.key] : {ArrowUp:-1,ArrowDown:1}[event.key];
      if (!step) return;
      event.preventDefault();
      choices[page] = (index + step + entries.length) % entries.length;
      $('slots').children[choices[page]].firstElementChild.focus();
      renderDetail();
    };
    if (page!=='gear') row.append(button);
    return row;
  });
  $('detail-host').replaceChildren();
  $('slots').replaceChildren(...rows);
  $('slots').scrollTop = 0;
  renderDetail();
}
function selected(i) {
  if (!build.variants[i]) return;
  variantIndex = i;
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
    tab.querySelector('small').textContent = page==='warplan' && warBranches.length ?
      warBranches.filter(b=>warPlan(b)).length+' / '+warBranches.length : items(page).length+' '+pages[page].unit;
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
  $('reader').style?.setProperty('--class-bg','url("'+artUrl('bg-'+b.class)+'")');
  buildKey = key;
  warBranches = warOrder.flatMap(key=>{
    const branch = b.warplanCatalog?.find?.(entry=>entry?.key===key);
    return branch && Array.isArray(plans[key]) ? [{...branch,plans:plans[key]}] : [];
  });
  choices = {};
  category = Object.keys(pages).find(page => page==='warplan' ?
    warBranches.some(branch=>warPlan(branch,i)) : b.variants[i][pages[page].key]?.length) || 'gear';
  $('active').hidden = $('library').hidden = $('history').hidden = $('highlight').hidden = false;
  $('welcome').hidden = true;
  $('entry').value = b.bd;
  const source = b.source;
  $('source').textContent = [classes[b.class] || b.class,b.bd,source?.season != null ? 'S' + source.season : '',source?.channel].filter(Boolean).join(' · ');
  $('snapshot').hidden = false;
  $('snapshot-info').textContent = source ? (cached ? '本机缓存' : '暗黑核') + ' · 修订 ' + source.revision : '旧版缓存 · 来源修订未知';
  const issues = source?.issues || [];
  $('import-issues').hidden = !issues.length;
  $('import-issues').open = false;
  $('issue-count').textContent = '部分导入 · 查看 ' + issues.length + ' 项未确认内容';
  $('issue-list').replaceChildren(...issues.map(issue => node('li',issue)));
  $('restore').hidden = !backup;
  $('restore').textContent = backup ? '恢复完整缓存 · ' + backup : '';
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
$('reader').onkeydown = e=>{
  if(e.key==='Escape' && category==='gear') detail.querySelector('.dismiss-piece')?.click();
};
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
$('replace').onclick = () => {
  if ($('importer').hidden) $('entry').value = '';
  editor(true,true);
};
$('refresh').onclick = () => {
  $('entry').value = build.bd;
  feedback('刷新中，当前配装仍然可用。',true);
  send({refresh:true,build_key:buildKey});
};
$('restore').onclick = () => send({restore:true,build_key:buildKey});
$('form').onsubmit = event => {
  event.preventDefault();
  if ($('go').disabled) return;
  const input = $('entry').value.trim();
  if (!input) {feedback('请输入配装编号或公开分享链接。', false, true); $('entry').focus(); return;}
  feedback('正在读取公开配装与词条目录…', true);
  send({import:input});
};
$('importer').onkeydown = event => {
  if (event.key === 'Escape' && build && !$('go').disabled) editor(false, true);
};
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
function diagnosticsSettings({enabled, maxMb, path, error, alwaysShowDetails = false, hellwyrmAvailable = false, hellwyrmMinimap = true, hellwyrmWorld = true}) {
  $('hellwyrm-options').disabled = !hellwyrmAvailable;
  $('hellwyrm-unavailable').hidden = hellwyrmAvailable;
  $('hellwyrm-help').hidden = !hellwyrmAvailable;
  miniMapCheck.checked = hellwyrmMinimap;
  worldMapCheck.checked = hellwyrmWorld;
  detailsCheck.checked = alwaysShowDetails;
  if (category === 'gear') $('context-hint').textContent = gearHint();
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
