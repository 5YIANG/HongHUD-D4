const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

function panel() {
  const source = name => fs.readFileSync(path.join(__dirname, '../../src/desktop/web/panel.' + name), 'utf8');
  const make = () => ({
    children: [], dataset: {},
    get firstElementChild() { return this.children[0]; },
    append(...children) { this.children.push(...children); },
    replaceChildren(...children) { this.children = children; },
    contains() { return false; }, remove() {}, focus() {}, setAttribute() {}, removeAttribute() {}
  });
  const elements = Object.fromEntries(Array.from(source('html').matchAll(/ id="([^"]+)"/g), m => [m[1], make()]));
  const messages = [];
  const context = {
    overlayStates: {}, URL,
    Option: function(text, value) { return {text,value}; },
    document: {getElementById:id => elements[id], createElement:make, createElementNS:make, querySelectorAll:() => []},
    window: {matchMedia:() => ({matches:true,addEventListener(){}}),
      ipc:{postMessage:message => messages.push(JSON.parse(message))}}
  };
  vm.runInNewContext(source('js'), context);
  assert.deepEqual(messages.shift(),{ready:true});
  return {context, elements, messages};
}

test('status separates missing guidance, invalid selection and an explicit F9 choice', () => {
  const {context, elements} = panel();
  vm.runInNewContext("build = {variants:[{nodes:[],gearAffixes:[]}]}; stateId.Idle = 'idle'", context);
  const paused = {variant:0, state:'idle', visible:false};
  context.runtime({...paused, visibility_requested:true});
  assert.match(elements.engine.textContent, /切换方案/);
  assert.equal(elements.visibility.textContent, '高亮暂不可用');
  assert.equal(elements.byline.hidden, true);
  context.runtime({...paused, error:'选择不可用', visibility_requested:true});
  assert.equal(elements.engine.textContent, '选择不可用');
  assert.equal(elements.byline.hidden, true);
  for (const status of [paused, {...paused, visibility_requested:false}]) {
    context.runtime(status);
    assert.match(elements.engine.textContent, /F9/);
    assert.equal(elements.visibility.textContent, '高亮已隐藏');
  }
  context.runtime({...paused, visible:true, visibility_requested:true});
  assert.equal(elements.visibility.textContent, '高亮已开启');
});

test('guide directory links open externally without submitting the import form', () => {
  const {elements, messages} = panel();
  const href = 'https://infinitybuilds.gg/zh/builds';
  elements.entry.value = '25BM';
  let prevented = false;
  elements['guide-sites'].onclick({target:{closest:()=>({href})},preventDefault(){prevented=true;}});
  assert.ok(prevented);
  assert.deepEqual(messages,[{guideSite:href}]);
  assert.equal(elements.entry.value,'25BM');
});

test('ambiguous charm keeps its own affix but adds no icon or inferred set', () => {
  const {context:c}=panel();
  const src={type:'Charm',name:'Shared title',mods:[{name:'speed'}]};
  const guide={charmCatalog:{affixes:{charm:[{key:'speed'}]}}};
  const model=c.talismanModel({source:{charms:[null,src]}},guide);
  assert.equal(model.slots[1].name,src.name);
  assert.equal(model.slots[1].info,undefined);
  assert.equal(model.slots[1].affixes[0].key,src.mods[0].name);
  assert.equal(model.sets.size,0);
});

test('malformed seal and equipment modifiers do not break the gear page', () => {
  const {context:c} = panel();
  const seal = {key:'seal',icon:1,mods:{}};
  const guide = {charmCatalog:{seal:[{key:'seal',icon:1,slots:4}]}};
  const v = {source:{charms:[seal],gear:{0:{name:'头盔',mods:[{name:42},null]}}}};
  assert.equal(c.talismanModel(v,guide).capacity,4);
  seal.mods = [{name:'Talisman_SealAffix_AdditionalCharmSlot'}];
  assert.equal(c.talismanModel(v,guide).capacity,5);
  const target = c.document.createElement('div');
  c.itemCard({name:'头盔',slot:'头盔',unresolved:2},false,guide,v,target);
  assert.equal(target.dataset.grade,'common');
});

test('item cards match client types and only project verified gem effects', () => {
  const {context:c} = panel();
  function card(itemType,equipType,slot) {
    const item = {name:'装备',slot};
    const raw = {name:item.name,type:'uniqueItem',key:'U',itemType,
      sockets:[{type:'gem',key:'G',icon:1}]};
    const v = {source:{gear:{5:raw}},gearAffixes:[item]};
    const guide = {gearEffects:{uniqueItem:{U:{name:raw.name,equipType,armor:'暗金详情'}}},
      gearSockets:{gems:[{key:'G',icon:1,name:'宝石',affixesDesc:['武器：武器加成']}]}};
    const target = c.document.createElement('div');
    c.itemCard(item,false,guide,v,target);
    const rows = target.firstElementChild.children;
    return [rows.find(x=>x.className==='item-base')?.textContent,
      rows.find(x=>x.className==='socket').children[1].textContent];
  }
  assert.deepEqual(card('TwoHandedSword','Sword2H','双手剑'),['暗金详情','武器加成']);
  assert.deepEqual(card('Totem','OffHandTotem','图腾'),['暗金详情','武器加成']);
  assert.deepEqual(card('Crossbow','Crossbow2H','弩'),[undefined,'武器加成']);
  assert.deepEqual(card('Shield','Shield','盾牌'),['暗金详情','宝石']);
});

const legacy = {bd:'25BM', class:'Barbarian', variants:[{name:'开荒', nodes:[]}]};

test('guide affixes use all client prism icons in catalog order, including tempered labels', () => {
  const {context:c}=panel();
  const catalog=require('../../data/prisms.json');
  c.loadCatalogs({}, {}, [], catalog);
  for(const {label,snoItem} of catalog.entries){
    for(const name of [label,label+'（回火）']){
      const line=c.document.createElement('label');
      c.appendPrisms(line,name);
      assert.deepEqual(Array.from(line.firstElementChild.children,img=>img.src),
        snoItem.map(id=>'http://hudart.localhost/prism-'+id),name);
    }
  }
  const unknown=c.document.createElement('label');
  c.appendPrisms(unknown,'未确认词缀');
  assert.equal(unknown.children.length,0);
});

test('Barbarian overview keeps both two-handers above dual wield without reordering targets', () => {
  const {context:c,elements:e}=panel();
  const gear={5:{name:'钝击',itemType:'Mace2H'},6:{name:'同名剑',itemType:'Sword'},
    12:{name:'劈砍',itemType:'Polearm'},13:{name:'同名剑',itemType:'Sword'}};
  const labels={Mace2H:'双手锤',Sword:'剑',Polearm:'长柄武器'};
  function layout(className,ids){
    const source={gear:Object.fromEntries(ids.map(id=>[id,gear[id]]))};
    const gearAffixes=ids.map(id=>({slot:labels[gear[id].itemType],name:gear[id].name,labels:[]}));
    c.show({...legacy,class:className,variants:[{name:'装备',nodes:[],source,gearAffixes}]},0,1,true,null);
    c.browse('gear');
    ids.forEach((id,i)=>assert.equal(c.sourceItem(gearAffixes[i]),gear[id]));
    return Array.from(e.slots.children,row=>row.dataset.hand);
  }
  assert.deepEqual(layout('Barbarian',[5,6,12,13]),['0','2','1','3']);
  assert.deepEqual(layout('Barbarian',[5,6,13]),['0','2','3']);
  assert.deepEqual(layout('Barbarian',[13]),['3']);
  assert.deepEqual(layout('Rogue',[5,12,13]),['0','1','2']);
});

test('unconfigured modules are independent of other variants and unresolved targets', () => {
  const {context:c,elements:e}=panel();
  e.slots.parentElement={};
  const b={...legacy,source:{revision:'s16',issues:['方案 2 · 技能节点未匹配']},variants:[
    {name:'开荒',nodes:[],paragon:[],source:{gear:{},skill:{},paragon:{}}},
    {name:'进阶',nodes:[],unmatched:1,source:{skill:{unknown:1},gear:{0:{name:'头盔'}}}}
  ]};
  c.show(b,0,9,true,null);
  for(const page of ['gear','skills','boards','merc','warplan']){
    c.browse(page);
    assert.equal(e.empty.hidden,false);
    assert.match(e.empty.textContent,/未配置/);
    assert.equal(e.slots.children.length,0);
  }
  c.selected(1);
  c.browse('skills');
  assert.match(e.empty.textContent,/未读到/);
  c.browse('gear');
  assert.equal(e.slots.children.length,1);
  assert.equal(e.empty.hidden,true);
  c.selected(0);
  assert.equal(e.slots.children.length,0);
  assert.equal(e.empty.hidden,false);
  assert.equal(b.variants[1].gearAffixes,undefined);
});

test('world boss settings, preview and schedule stay independent of guide selection', () => {
  const {context, elements:e, messages} = panel();
  context.bossSettings(5,false,false);
  const at = Math.floor(new Date(2026,11,15,23,45).getTime()/1000);
  context.bossTick(at-300,at,12600,at,false);
  assert.equal(e['boss-clock'].textContent,'00:05:00');
  assert.equal(e['boss-btn'].dataset.alert,'true');
  assert.equal(e['boss-list'].children.length,3);
  assert.equal(e['boss-list'].children[0].textContent,'明天');
  context.bossTick(at,at+12600,12600,at,false);
  assert.equal(e['boss-clock'].textContent,'预计已刷新');
  assert.equal(e['boss-time'].textContent,'03:30:00');
  context.bossTick(at+60,at+12600,12600,null,false);
  assert.equal(e['boss-btn'].dataset.alert,'false');
  e['boss-lead'].value = '0';
  e['boss-lead'].onchange();
  assert.deepEqual(messages.shift(),{boss:{lead:0,sound:false,pinned:false}});
  context.bossSettings(0,false,false);
  assert.ok(e['boss-sound'].disabled);
  e['boss-pinned'].checked = true;
  e['boss-pinned'].onchange();
  assert.deepEqual(messages.shift(),{boss:{lead:0,sound:false,pinned:true}});
  context.bossSettings(60,true,false,true);
  context.bossTick(at+90,at+12600,12600,null,false);
  assert.equal(e['boss-status'].textContent,'提前 1 小时提醒');
  assert.equal(e['boss-pinned'].checked,true);
  assert.equal(e['boss-lead'].value,'60');
  e['boss-preview'].onclick();
  assert.deepEqual(messages.shift(),{boss:'preview'});
  context.bossTick(at+61,at+12600,12600,null,true);
  assert.equal(e['boss-clock'].textContent,'提醒预览');
  context.bossSettings(0,false,true);
  assert.equal(e['boss-error'].hidden,false);
});

test('class hint follows the active skills tab, variant and build, including an old cache', () => {
  const {context, elements} = panel();
  const hint = elements['class-hint'];
  const variants = [{name:'第一套',nodes:[]},{name:'空',nodes:[]}];
  context.show({...legacy,variants},0,12,false,null,['长柄武器专精  /  旋风斩·自动',null]);
  assert.equal(hint.hidden,true);
  context.browse('skills');
  assert.equal(hint.textContent,'攻略目标 · 长柄武器专精  /  旋风斩·自动');
  assert.equal(hint.hidden,false);
  context.selected(1);
  assert.equal(hint.hidden,true);
  assert.equal(hint.textContent,'');
  context.selected(0);
  assert.equal(hint.hidden,false);
  context.browse('boards');
  assert.equal(hint.hidden,true);
  context.show({...legacy, class:'Rogue'},0,13,true,null);
  context.browse('skills');
  assert.equal(hint.hidden,true);
  assert.equal(hint.textContent,'');
});

test('old builds open without a network request and refresh failure keeps the active plan', () => {
  const {context, elements, messages} = panel();
  context.show(legacy,0,11,true,null);
  assert.match(elements['snapshot-info'].textContent,/旧版缓存/);
  assert.equal(elements.restore.hidden,true);
  assert.equal(messages.length,0);
  elements.refresh.onclick();
  assert.deepEqual(messages.shift(),{refresh:true,build_key:11});
  assert.equal(elements.variants.disabled,true);
  context.feedback('网络错误',false,true);
  assert.equal(elements.variants.disabled,false);
  assert.equal(elements.variants.value,'0');
  assert.equal(elements.library.hidden,false);
  assert.equal(elements.feedback.textContent,'网络错误');
  elements.recover.onclick();
  assert.deepEqual(messages.shift(),{variant:0,build_key:11});
});

test('partial import exposes raw unknown slot as text, leaves skills available and offers a complete backup', () => {
  const {context, elements, messages} = panel();
  const issue = '未识别装备部位 <new-slot>';
  const build = {...legacy, source:{season:16,channel:'ptr',revision:'321',issues:[issue]},
    variants:[{name:'开荒',nodes:[{name:'突刺打击',points:1,kind:'skill'}]}]};
  context.show(build,0,13,true,'25Cq');
  assert.equal(elements.restore.hidden,true);
  assert.equal(elements.restore.textContent,'');
  context.show(build,0,13,true,build.bd);
  assert.match(elements.source.textContent,/S16.*ptr/);
  assert.match(elements['snapshot-info'].textContent,/本机缓存.*321/);
  assert.equal(elements['import-issues'].hidden,false);
  assert.equal(elements['issue-list'].firstElementChild.textContent,issue);
  assert.equal(elements['list-title'].textContent,'技能节点');
  assert.equal(elements.slots.children.length,1);
  context.browse('gear');
  assert.match(elements.empty.textContent,/未读到/);
  assert.equal(elements.restore.hidden,false);
  assert.equal(elements.restore.textContent,'恢复本攻略完整版本');
  elements.restore.onclick();
  assert.deepEqual(messages.shift(),{restore:true,build_key:13});
  context.show({...legacy,source:{revision:'322',issues:[]}},0,14,false,null);
  assert.equal(elements['import-issues'].hidden,true);
  assert.equal(elements['issue-list'].children.length,0);
  assert.equal(elements.restore.hidden,true);
});

test('returning from a refresh offer keeps the active plan and boss clock', () => {
  const {context, elements, messages} = panel();
  context.show(legacy,0,21,true,null);
  context.previewGuide(3,{...legacy,variants:[{name:'方案一'},{name:'方案二'}]},null,false,true);
  context.bossTick(100,165,12600,165,false);
  elements['offer-back'].onclick();
  assert.deepEqual(messages.shift(),{offer_ticket:3});
  context.dismissOffer();
  assert.equal(elements.variants.value,'0');
  assert.equal(elements.refresh.disabled,false);
  assert.equal(elements['boss-clock'].textContent,'00:01:05');
  assert.equal(messages.length,0);
});

test('duplicate display names remain distinguishable by source position and offer ticket', () => {
  const {context, elements, messages} = panel();
  context.show(legacy,0,21,true,null);
  context.previewGuide(3,{...legacy,variants:[{name:'同名'},{name:'同名'}],source:{issues:['技能目录不可用']}},null,false,true);
  const [first,second] = elements['offer-options'].children;
  assert.notEqual(first.firstElementChild.firstElementChild.textContent,second.firstElementChild.firstElementChild.textContent);
  assert.match(elements['offer-note'].textContent,/技能目录不可用.*重新确认/);
  assert.equal(elements.refresh.disabled,true);
  second.onclick();
  assert.equal(messages.length,0);
  elements['offer-use'].onclick();
  assert.deepEqual(messages.shift(),{offer_ticket:3,choose_index:1,favorite_only:false});
  context.dismissOffer();
  assert.equal(elements.refresh.disabled,false);
  assert.equal(elements.variants.value,'0');
});

// Opt in after public_plans_round_trip_through_desktop_selection. Playwright is
// a local verification tool only, not a desktop app or CI dependency.
if (process.env.D4_IMPORT_EXPORT) test('render all exported sessions offline in Chromium', async t => {
  const {chromium} = require('playwright-core');
  const dir = process.env.D4_IMPORT_EXPORT;
  const browser = await chromium.launch({headless:true});
  t.after(() => browser.close());
  const page = await browser.newPage({locale:'zh-CN'});
  await page.context().setOffline(true);
  const atlas = fs.readFileSync(path.join(__dirname,'../../data/panel.pack'));
  const index = require('../../data/panel-index.json');
  const errors = [];
  await page.route('http://hudart.localhost/**',route=>{
    const id = new URL(route.request().url()).pathname.slice(1);
    if (!index[id]) { errors.push(id); return route.abort(); }
    const [start,length] = index[id];
    return route.fulfill({body:atlas.subarray(start,start+length),headers:{'Access-Control-Allow-Origin':'*'},
      contentType:id.startsWith('font-')?'font/woff2':atlas[start]===137?'image/png':'image/webp'});
  });
  page.on('pageerror', e => errors.push(e.message));
  const read = (name, encoding='utf8') => fs.readFileSync(path.resolve(__dirname, '../../src/desktop/web',name), encoding);
  const css = read('panel.css').replace('__CITADEL__', read('citadel.jpg','base64'));
  const js = read('panel.js').replace('/* OVERLAY_STATES */','const overlayStates={};window.sent=[];window.ipc={postMessage(m){sent.push(m)}};');
  await page.setContent(read('panel.html')
    .replace('__BRAND_ICON__',read('../../../brand/variants-3d-open/app-black.svg','base64'))
    .replace('__WORDMARK__',read('../../../brand/variants-3d-open/wordmark.svg','base64'))
    .replace('__APP_VERSION__','0.0.6').replace('/* PANEL_CSS */',css).replace('/* PANEL_JS */',js));
  await page.evaluate(args=>loadCatalogs(...args), ['panel-meta','skilltree_zhCN','skills_zhCN']
    .map(f=>require('../../data/'+f+'.json')));
  const files = fs.readdirSync(dir).filter(name => /^[a-zA-Z0-9]+-\d+\.json$/.test(name));
  assert.equal(files.length,55);
  for (const [width,height] of [[1040,660],[380,480],[760,600]]) {
    await page.setViewportSize({width,height});
    await page.evaluate(() => diagnosticsSettings({enabled:false, maxMb:2, path:'diagnostics.jsonl'}));
    await page.click('#settings-btn');
    const details = page.locator('#always-show-details');
    assert.equal(await details.isChecked(), true);
    await details.uncheck();
    assert.equal(await details.isDisabled(), true);
    await page.evaluate(() => diagnosticsSettings({enabled:false, maxMb:2, path:'diagnostics.jsonl', alwaysShowDetails:false}));
    assert.equal(await details.isChecked(), false);
    assert.ok(await page.locator('#settings').evaluate(d => d.scrollWidth <= d.clientWidth));
    await page.click('#settings button');
    await page.click('#settings-btn');
    assert.equal(await details.isChecked(), false);
    await page.click('#settings button');
    let branches = 0, targets = 0, points = 0;
    for (const file of files) {
      const session = JSON.parse(fs.readFileSync(path.join(dir,file),'utf8'));
      const screen = await page.evaluate(({build,variant}) => {
        // The Rust round-trip test checks these fixture maps against panel_guides.
        const guides = Object.fromEntries((build.warplanCatalog || []).map(b=>
          [b.key,build.variants.map(v=>v.source.warplan?.[b.key] ?? null)]));
        show(build,variant,123,true,build.source.issues.length ? '25BM' : null,[],guides);
        window.sent.length = 0;
        previewGuide(7,build,variant,false,false);
        const row=$('offer-options').children[variant];
        if(!row || row.getAttribute('aria-pressed')!=='true') throw Error('missing selected plan');
        const active=(build.variants[variant].source.equipSkills||[]).filter(s=>s?.key||s?.icon);
        if(active.length!==row.querySelectorAll('.loadout-icon').length)throw Error('skill count '+build.bd+' '+variant);
        for(const mark of row.querySelectorAll('.inventory')){
          mark.onpointermove();
          if(!offerCard.querySelector('h3')||offerCard.querySelector('input:enabled'))throw Error('editable preview');
          mark.onpointerleave();
        }
        if(window.sent.length)throw Error('preview changed selection');
        cancelGuide();
        previewGuide(8,build,variant,false,true,build,variant,true);
        if(document.querySelector('.diff-row'))throw Error('identical versions differ');
        cancelGuide();
        window.sent.length = 0;
        const main = document.querySelector('main');
        let overflow = 0;
        for (const tab of document.querySelectorAll('[role=tab]')) {
          tab.click();
          if(tab.dataset.page==='gear'){
            const gear=Object.values(build.variants[variant].source.gear||{}).filter(g=>g?.name);
            const displayed=items('gear').map(sourceItem);
            if(gear.length!==displayed.length||gear.some(g=>!displayed.includes(g)))throw Error('gear slots '+build.bd+' '+variant);
            for(const [i,g] of displayed.entries()){
              const row=$('slots').children[i];
              const sockets=(g.sockets||[]).filter(Boolean);
              const badges=row.querySelectorAll('.inlay');
              if(badges.length!==sockets.length)throw Error('socket count '+g.name);
              badges.forEach((badge,j)=>{
                const s=sockets[j];
                const info=build.gearSockets[s.type==='rune'?'runes':'gems'].find(x=>x.key===s.key&&x.icon===s.icon);
                if(badge.textContent!==info.name||badge.getBoundingClientRect().top<row.querySelector('.slot-name').getBoundingClientRect().bottom-.5)
                  throw Error('socket label '+build.bd+' '+g.name+' '+info.name+' @ '+innerWidth);
              });
              renderDetail(i);
              const rect=detail.getBoundingClientRect();
              if(rect.top<0||rect.left<0||rect.right>innerWidth||rect.bottom>innerHeight||
                 !detail.querySelector('h3').textContent.includes(g.name)||
                 /NaN|undefined|\{(?:VALUE|c_)|◇/i.test(detail.textContent))
                throw Error('equipment detail '+build.bd+' '+g.name+' '+JSON.stringify(rect));
            }
            renderDetail();
          }
          if(tab.dataset.page==='merc'){
            const field=document.querySelector('.merc-field');
            if(field){
              const svg=field.querySelector('svg'),view=svg.getAttribute('viewBox');
              svg.dispatchEvent(new WheelEvent('wheel',{deltaY:-120,bubbles:true}));
              if(field.querySelector('.map-tools')||svg.getAttribute('viewBox')!==view)
                throw Error('mercenary view must stay fixed');
            }
            const plan=build.variants[variant].source.mercenary;
            const actual=[...document.querySelectorAll('.merc-node.chosen')].map(n=>n.dataset.key).sort();
            const wanted=Object.keys(plan?.spentMap||{}).filter(k=>plan.spentMap[k]>0).sort();
            if(JSON.stringify(actual)!==JSON.stringify(wanted))throw Error('mercenary route '+build.bd+' '+variant);
          }
          if(tab.dataset.page==='boards' && items('boards').length && build.variants[variant].paragonTopologyComplete){
            const boards=items('boards');
            if(document.querySelectorAll('.gate-link').length!==boards.length-1 ||
              document.querySelectorAll('.cell.chosen').length!==boards.reduce((n,b)=>n+b.selected.length,0))
              throw Error('board route '+build.bd);
            document.querySelector('.board-jump').click();
            document.querySelector('.cell.chosen').dispatchEvent(new MouseEvent('click'));
            if(!document.querySelector('.cell-info strong')) throw Error('board detail');
          }
          if (tab.dataset.page==='skills' && items('skills').length) {
            const marks = document.querySelectorAll('#atlas .talent.chosen');
            if (marks.length!==items('skills').length) throw Error('skill count '+build.bd+' '+variant+' '+marks.length);
            if (document.querySelectorAll('#atlas polyline').length!==trees[build.class].connections.length)
              throw Error('missing edges');
            const map=document.querySelector('.atlas-view svg'), view=map.getAttribute('viewBox');
            const buttons=document.querySelectorAll('.map-tools button');
            const bg=map.querySelector('image.tree-backdrop'),talent=map.querySelector('.talent');
            const scale=el=>el.getScreenCTM().a;
            const base=scale(bg),first=scale(talent);
            if(!bg||map.viewBox.baseVal.width!==2200) throw Error('tree initial scale');
            for(let i=0;i<7;i++)buttons[2].click();
            if(Math.abs(scale(bg)/base-2)>.001||Math.abs(scale(talent)/first-2)>.001)throw Error('bound zoom');
            buttons[1].click();
            if(map.getAttribute('viewBox')!==view) throw Error('map reset');
            document.querySelector('.skill-jump')?.click();
          }
          overflow = Math.max(overflow,main.scrollWidth-main.clientWidth,document.body.scrollWidth-innerWidth);
        }
        let branches=0, targets=0, points=0;
        for (const [index,item] of items('warplan').entries()) {
          if (choices.warplan !== index) $('slots').children[index].firstElementChild.click();
          const plan = build.variants[variant].source.warplan?.[item.key];
          const mini=$('slots').children[index].querySelector('.war-chart');
          if(!mini||mini.querySelectorAll('.planned').length!==Object.keys(plan||{}).length)
            throw Error('mini '+item.key);
          const list = [...detail.querySelectorAll('.plan-node')];
          const marks = [...detail.querySelectorAll('g.planned')];
          if (list.length !== Object.keys(plan || {}).length || marks.length !== list.length)
            throw Error('Unexpected targets '+item.key);
          if (plan) branches++;
          for (const [i,button] of list.entries()) {
            const name = button.firstElementChild.textContent;
            const rank = Number.parseInt(button.lastElementChild.textContent,10);
            if (!item.nodes.some(n=>n.name===name && plan[n.id]===rank) ||
                marks[i].querySelector('text').textContent !== String(rank)) throw Error(name);
            targets++;
            points+=rank;
          }
          if (build.bd==='25BM' && variant===4 && index===0) {
            if (!detail.textContent.includes('未提供') || list.length) throw Error('missing branch');
            const preview = $('plan-preview');
            preview.value = '1';
            preview.dispatchEvent(new Event('change'));
            detail.querySelector('.plan-node').focus();
            if (!detail.textContent.includes('仅预览第 2 套') || !detail.textContent.includes('4 个节点 · 10 点') ||
                !detail.querySelector('g.pointed') || !detail.querySelector('.plan-caption').textContent.includes('上限'))
              throw Error('preview');
          }
          overflow = Math.max(overflow,main.scrollWidth-main.clientWidth,document.body.scrollWidth-innerWidth);
        }
        if (window.sent.length) throw Error('browsing changed active selection');
        return {branches,targets,points,overflow,index:Number($('variants').value),partial:!$('import-issues').hidden};
      },session);
      branches+=screen.branches;
      targets+=screen.targets;
      points+=screen.points;
      assert.equal(screen.overflow,0,file+' @ '+width);
      assert.equal(screen.index,session.variant);
      assert.equal(screen.partial,session.build.source.issues.length>0);
    }
    assert.deepEqual([branches,targets,points],[295,2107,3829]);
  }
  await page.setViewportSize({width:1240,height:790});
  await page.evaluate(({build,variant})=>{
    show(build,variant,456,true,null);
    setShelf([
      {id:build.bd,title:build.title,class:build.class,variant,complete:true},
      {id:'aB',title:'游侠测试',class:'Rogue',name:'开荒',season:16,variant:1,starred:true},
      {id:'Ab',title:'游侠测试二',class:'Rogue',variant:0,starred:false}
    ]);
    window.sent.length=0;
  }, JSON.parse(fs.readFileSync(path.join(dir,'25BM-5.json'))));
  assert.equal(await page.locator('.slot .equipment-mark').count(),12);
  assert.equal(await page.locator('.piece .core-affix').count(),60);
  await page.setViewportSize({width:2560,height:1440});
  await page.locator('.piece .slot').nth(8).hover({position:{x:12,y:17}});
  await page.evaluate(()=>document.fonts.ready);
  const geometry=await page.locator('#target-detail').evaluate(card=>{
    const body=card.querySelector('.card-body');
    const icon=body.querySelector('.equipment-mark').getBoundingClientRect();
    const box=card.getBoundingClientRect();
    return [card.offsetWidth,body.dataset.heading,getComputedStyle(body).fontSize,
      getComputedStyle(body.querySelector('h3')).fontSize,
      Math.round(icon.x+icon.width/2-box.x),Math.round(icon.y+icon.height/2-box.y)];
  });
  assert.deepEqual(geometry,[536,'HongHUD 攻略目标','26px','35px',444,148]);
  assert.deepEqual(await page.locator('#target-detail').evaluate(card=>{
    const skin=getComputedStyle(card,'::before'), frame=getComputedStyle(card,'::after');
    return [skin.top,skin.borderImageWidth,frame.backgroundSize].map(v=>Math.round(parseFloat(v)));
  }),[67,107,89]);
  await page.setViewportSize({width:1240,height:790});
  assert.ok(await page.locator('.gear-grid').evaluate(grid=>grid.scrollHeight<=grid.clientHeight));
  await page.locator('.emblem .class-mark').evaluate(el=>el.decode());
  assert.ok(await page.locator('.piece .inventory').evaluateAll(frames=>frames.every(el=>{
    const {width,height} = el.getBoundingClientRect();
    return width>0 && Math.abs(height-width*1.5)<1;
  })));
  const helm = page.locator('.piece .slot').first();
  const cardGeometry = () => page.locator('#target-detail, .item-head h3, .item-head .equipment-mark, .item-rule, .card-body .core-affix')
    .evaluateAll(nodes=>nodes.map(n=>n.getBoundingClientRect().toJSON()));
  await helm.hover();
  await page.evaluate(()=>document.fonts.ready);
  const hovering = await cardGeometry();
  await helm.click();
  assert.equal(await page.isVisible('.dismiss-piece'),true);
  assert.deepEqual(await cardGeometry(),hovering);
  await page.locator('.gear-detail .equipment-mark').evaluate(el=>el.decode());
  assert.equal(await page.locator('.gear-detail .socket img').count(),2);
  assert.equal(await page.locator('.card-body .roll').first().textContent(),'+121');
  assert.equal(await page.locator('.card-body .core-affix').count(),5);
  await page.mouse.move(2,2);
  assert.equal(await page.isVisible('.card-body'),true);
  await page.keyboard.press('Escape');
  assert.equal(await page.isVisible('.card-body'),false);
  // Explicit presentation fixtures for grades absent from the saved public plans.
  await page.evaluate(async()=>{
    const original=variant().source.gear[0];
    try {
      for(const grade of Object.keys(gradeNames)){
        variant().source.gear[0]={...original,mythic:false,type:grade};
        renderDetail(0);
        const css=getComputedStyle(detail,'::before');
        if(detail.dataset.grade!==grade||!css.borderImageSource.includes('tooltip-'+grade))throw Error(grade);
        const texture=new Image();
        texture.src=artUrl('tooltip-'+grade);
        await texture.decode();
      }
    } finally {
      variant().source.gear[0]=original;
      renderDetail();
    }
  });
  assert.equal(await page.isVisible('.emblem'),true);
  await page.click('#compare');
  await page.locator('.piece input').first().click();
  const change = await page.evaluate(()=>JSON.parse(window.sent.pop()));
  assert.equal(change.bd,'25BM');
  assert.equal(change.core_affix,'点力量');
  assert.match(await page.locator('#source').textContent(),/文台L/);
  assert.doesNotMatch(await page.locator('#headline').textContent(),/【文台L】/);
  const rows = page.locator('.guide-open');
  assert.match(await rows.first().textContent(),/aB/);
  await page.selectOption('#guide-class','Rogue');
  assert.equal(await rows.count(),2);
  await page.click('#only-stars');
  assert.equal(await rows.count(),1);
  for (const query of ['开荒','s16','游侠测试']) {
    await page.fill('#guide-search',query);
    assert.equal(await rows.count(),1);
  }
  await page.fill('#guide-search','missing');
  assert.equal(await rows.count(),0);
  await page.click('#clear-filters');
  assert.equal(await rows.count(),3);
  await page.click('#star-current');
  await page.click('#manage');
  await page.locator('.shelf-action').first().click();
  await page.click('#forget-guide .secondary');
  await page.locator('.shelf-action').first().click();
  await page.click('#confirm-forget');
  await page.setViewportSize({width:380,height:480});
  await page.click('#shelf-toggle');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'guide-search');
  await page.keyboard.press('Escape');
  assert.equal(await page.isVisible('#shelf'),false);
  await page.click('#shelf-toggle');
  await rows.first().click();
  assert.deepEqual(await page.evaluate(()=>window.sent.map(m=>JSON.parse(m))),[
    {guide:'25BM',action:'star',build_key:456,on:true},
    {guide:'aB',action:'forget',build_key:456},
    {guide:'aB',action:'open',build_key:456}
  ]);
  assert.deepEqual(errors,[]);
});

test('share text extracts only valid planner links and keeps the requested plan',()=>{
  const {context:c}=panel();
  const link='https://www.d2core.com/d4/planner?bd=25BM&var=5';
  assert.equal(c.parseGuideText('野蛮人旋风斩最新BD，暗黑核编号：25BM')[0].id,'25BM');
  assert.equal(c.parseGuideText('【作者】 '+link+'。复制链接')[0].input,link);
  assert.equal(c.parseGuideText(link+' '+link+' '+link.replace('25BM','25At')).length,2);
  for(const bad of ['无关内容','https://d2core.com.example.org/d4/planner?bd=25BM',link+'x',link.replace('var=5','var=0')])
    assert.equal(c.parseGuideText(bad).length,0);
});

test('five sources preserve variant selectors, article origin and reject lookalikes',()=>{
  const {context:c,elements:e,messages}=panel();
  const links=['https://www.d2core.com/d4/planner?bd=25BM&var=5','https://maxroll.gg/d4/planner/abc#2',
    'https://d4builds.gg/builds/build-name/?var=0','https://mobalytics.gg/diablo-4/builds/test?ws-ngf5-1=activeVariantId%2C5',
    'https://infinitybuilds.gg/en/builds/abc?variant=v-a'];
  const article='https://maxroll.gg/d4/build-guides/example';
  assert.deepEqual(Array.from(c.parseGuideText([...links,...links].join(' ')),l=>l.input),links);
  for(const bad of ['https://maxroll.gg.example.com/d4/planner/profile','https://mobalytics.gg@evil.example/diablo-4/builds/x','http://d4builds.gg/builds/x/'])
    assert.equal(c.parseGuideText(bad).length,0);
  e['import-dialog'].open=true;
  e.offer.hidden=true;
  c.articleLinks(links,article);
  assert.equal(e['paste-list'].children.length,5);
  e['paste-list'].children[2].onclick();
  assert.deepEqual(messages.at(-1),{import:links[2],online:true,articleUrl:article});
});

test('bookmark and cancel never request activation',()=>{
  const {context:c,elements:e,messages}=panel();
  c.previewGuide(8,legacy,0,false,false);
  e['offer-save'].onclick();
  assert.deepEqual(messages.shift(),{offer_ticket:8,choose_index:0,favorite_only:true});
  c.feedback('读取',true);
  e['abort-guide'].onclick();
  assert.deepEqual(messages.shift(),{cancel_import:true});
  assert.equal(e.go.disabled,false);
});
