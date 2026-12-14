const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

function panel() {
  const source = name => fs.readFileSync(path.join(__dirname, '../src/panel.' + name), 'utf8');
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
    overlayStates: {},
    Option: function(text, value) { return {text,value}; },
    document: {getElementById:id => elements[id], createElement:make, createElementNS:make, querySelectorAll:() => []},
    window: {matchMedia:() => ({matches:true,addEventListener(){}}),
      ipc:{postMessage:message => messages.push(JSON.parse(message))}}
  };
  vm.runInNewContext(source('js'), context);
  assert.deepEqual(messages.shift(),{ready:true});
  return {context, elements, messages};
}

const legacy = {bd:'25BM', class:'Barbarian', variants:[{name:'开荒', nodes:[]}]};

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
  assert.match(elements.source.textContent,/S16.*ptr/);
  assert.match(elements['snapshot-info'].textContent,/本机缓存.*321/);
  assert.equal(elements['import-issues'].hidden,false);
  assert.equal(elements['issue-list'].firstElementChild.textContent,issue);
  assert.equal(elements['list-title'].textContent,'技能节点');
  assert.equal(elements.slots.children.length,1);
  context.browse('gear');
  assert.match(elements.empty.textContent,/未读到/);
  assert.equal(elements.restore.hidden,false);
  assert.match(elements.restore.textContent,/25Cq/);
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
  context.offerPlans(3,'25BM','刷新',['方案一','方案二'],[],true);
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
  context.offerPlans(3,'25BM','刷新',['同名','同名'],['技能目录不可用'],true);
  const [first,second] = elements['offer-options'].children;
  assert.notEqual(first.textContent,second.textContent);
  assert.match(elements['offer-note'].textContent,/技能目录不可用.*重新确认/);
  assert.equal(elements.refresh.disabled,true);
  second.onclick();
  assert.deepEqual(messages.shift(),{offer_ticket:3,choose_index:1});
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
    return route.fulfill({body:atlas.subarray(start,start+length),contentType:atlas[start]===137?'image/png':'image/webp'});
  });
  page.on('pageerror', e => errors.push(e.message));
  const read = (name, encoding='utf8') => fs.readFileSync(path.resolve(__dirname, '../src',name), encoding);
  const css = read('panel.css').replace('__CITADEL__', read('citadel.jpg','base64'));
  const js = read('panel.js').replace('/* OVERLAY_STATES */','const overlayStates={};window.sent=[];window.ipc={postMessage(m){sent.push(m)}};');
  await page.setContent(read('panel.html')
    .replace('__BRAND_ICON__',read('../../brand/variants-3d-open/app-black.svg','base64'))
    .replace('__WORDMARK__',read('../../brand/variants-3d-open/wordmark.svg','base64'))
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
    assert.equal(await details.isChecked(), false);
    await details.check();
    assert.equal(await details.isDisabled(), true);
    await page.evaluate(() => diagnosticsSettings({enabled:false, maxMb:2, path:'diagnostics.jsonl', alwaysShowDetails:true}));
    assert.equal(await details.isChecked(), true);
    assert.ok(await page.locator('#settings').evaluate(d => d.scrollWidth <= d.clientWidth));
    await page.click('#settings button');
    await page.click('#settings-btn');
    assert.equal(await details.isChecked(), true);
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
        const main = document.querySelector('main');
        let overflow = 0;
        for (const tab of document.querySelectorAll('[role=tab]')) {
          tab.click();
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
            document.querySelector('.map-tools button:nth-child(2)').click();
            if(map.getAttribute('viewBox')===view) throw Error('map reset');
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
  assert.ok(await page.locator('.gear-grid').evaluate(grid=>grid.scrollHeight<=grid.clientHeight));
  await page.locator('.emblem img').evaluate(el=>el.decode());
  await page.locator('.piece .slot').first().click();
  await page.locator('.gear-detail .equipment-mark').evaluate(el=>el.decode());
  assert.equal(await page.locator('.gear-detail .socket img').count(),2);
  await page.keyboard.press('Escape');
  assert.equal(await page.isVisible('.emblem'),true);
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
