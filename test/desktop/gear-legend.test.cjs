const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');

test('74542 equipment symbols use the tooltip atlas bindings and recipe groups',()=>{
  const index=require('../../data/panel-index.json');
  const groups=require('../../data/panel-meta.json').temperGroups;
  const keys={bullet:2627966652,greater:2484882547,masterwork:4243918861,enhanced:3898583345,
    'temper-greater':968938351,reroll:173967197,transfiguration:1931182487,temper:1341171988,
    'temper-offensive':416022053,'temper-defensive':724651577,'temper-resource':591027816,
    'temper-mobility':1604205673,'temper-utility':432698484,'temper-weapon':3717525770,
    legendary:2706340597,unique:3759295089,mythic:385648328};
  for(const [key,id] of Object.entries(keys)){
    const origin=index['card-'+key][2];
    assert.ok(origin.startsWith('client/74542_')&&origin.endsWith('/'+id),key);
  }
  assert.equal(groups.Tempered_Generic_Armor_Tier3,'defensive');
  assert.equal(groups.Tempered_Damage_Generic_Type_Physical_Tier2,'offensive');
  assert.equal(groups.Tempered_Pet_Necro_InheritThorns_Tier3,undefined);
  for(const group of Object.values(groups))assert.ok(index['card-temper-'+group]);
});

if (process.env.D4_IMPORT_EXPORT) test('offline equipment legend shows client art and searches both languages', async t => {
  const {chromium} = require('playwright-core');
  const browser = await chromium.launch({headless:true});
  t.after(() => browser.close());
  const page = await browser.newPage({viewport:{width:1040,height:660}});
  await page.context().setOffline(true);
  const pack = fs.readFileSync(path.join(__dirname,'../../data/panel.pack'));
  const index = require('../../data/panel-index.json');
  await page.route('http://hudart.localhost/**',route=>{
    const id = new URL(route.request().url()).pathname.slice(1);
    if (!index[id]) return route.abort();
    const [start,length] = index[id];
    return route.fulfill({body:pack.subarray(start,start+length),contentType:'image/webp'});
  });
  const read = name => fs.readFileSync(path.join(__dirname,'../../src/desktop/web',name),'utf8');
  const js = (read('panel.js')+'\n'+read('target_card.js')).replace('/* OVERLAY_STATES */','const overlayStates={};window.ipc={postMessage(){}};');
  await page.setContent(read('panel.html').replace('/* PANEL_CSS */',read('panel.css')).replace('/* PANEL_JS */',js));
  await page.click('#settings-btn');
  await page.click('#settings-gear-key');
  const legend=page.locator('#gear-legend');
  const search=legend.locator('input');
  const icons=legend.locator('img');
  const rows=legend.locator('li');
  assert.equal(await icons.count(),17);
  assert.equal(await icons.evaluateAll(images=>Promise.all(images.map(i=>i.decode())).then(()=>images.every(i=>i.naturalWidth>0))),true);
  assert.doesNotMatch(await legend.innerText(),/\d{6,}/);
  await search.fill('太古 回火');
  assert.equal(await rows.count(),1);
  assert.equal(await icons.getAttribute('src'),'http://hudart.localhost/card-temper-greater');
  await search.fill('盾牌');
  assert.equal(await rows.innerText(),'防御回火');
  await search.fill('浅紫色');
  assert.match(await rows.innerText(),/嬗变加品质的精造目标/);
  await search.fill('not-in-the-legend');
  assert.match(await legend.innerText(),/未找到/);
  await page.click('#legend-close');
  assert.ok(await page.isVisible('#settings'));
  await page.keyboard.press('Escape');
  await page.evaluate(args=>loadCatalogs(...args), ['panel-meta','skilltree_zhCN','skills_zhCN']
    .map(f=>require('../../data/'+f+'.json')));
  const session = JSON.parse(fs.readFileSync(path.join(process.env.D4_IMPORT_EXPORT,'25BM-5.json')));
  const sample=await page.evaluate(({build})=>{
    const v=build.variants[0], item=v.gearAffixes[0], g=v.source.gear[0];
    const render=()=>targetPreview(item,build,v).rows.filter(r=>r.label);
    const card=document.createElement('aside');
    card.className='preview-item';
    $('import-dialog').append(card);
    itemCard(item,false,build,v,card);
    const desktop=Array.from(card.querySelectorAll('.core-affix'),line=>[
      line.dataset.icon,getComputedStyle(line.querySelector('.roll').lastElementChild).color,
      getComputedStyle(line.querySelector('input')).backgroundImage
    ]);
    card.remove();
    const rows=render();
    const check=()=>render().map(r=>r.runs.find(([tone])=>tone.startsWith('roll-')&&tone!=='roll-prefix')?.[0]);
    const mod=g.mods[4];
    delete mod.greater;
    const category=render()[4].icon;
    delete g.quality;
    const absent=check();
    g.quality=25;
    g.mods[1].critLevel=1;
    const ambiguous=render();
    delete g.mods[1].critLevel;
    g.quality=31;
    const noBonus=check();
    g.mods.push({name:'X2_Transfiguration_AddQuality',value:6});
    const bonus=g.mods.at(-1);
    const boosted=Array.from({length:15},(_,i)=>i+1).map(n=>{
      g.quality=25+n;
      bonus.value=n;
      return check();
    });
    // Upper boundary of the full client formula. Verify actual desktop CSS
    // as well as the serialized native runs above.
    card.replaceChildren();
    $('import-dialog').append(card);
    itemCard(item,false,build,v,card);
    const desktopBoost=Array.from(card.querySelectorAll('.core-affix'),line=>
      getComputedStyle(line.querySelector('.roll').lastElementChild).color);
    card.remove();
    bonus.name='X2_Transfiguration_AddQuality_Lesser';
    for(let n=1;n<=10;n++){
      g.quality=25+n;
      bonus.value=n;
      boosted.push(check());
    }
    const unknown=[[25,4],[25,0],[24,-1],[36,11],[41,16],[31,4],[29,null]].map(([q,n])=>{
      g.quality=q;
      bonus.value=n;
      return check();
    });
    bonus.name='X2_Transfiguration_AddQuality';
    g.quality=41;
    bonus.value=16;
    unknown.push(check());
    g.quality=29;
    bonus.value=4;
    g.mods.push({...bonus});
    unknown.push(check());
    g.mods.pop();
    g.mods[1].critLevel=1;
    unknown.push(check());
    delete g.mods[1].critLevel;
    delete g.mods[0].critLevel;
    unknown.push(check());
    return {desktop,desktopBoost,rows,category,absent,ambiguous,noBonus,boosted,unknown};
  },session);
  assert.deepEqual(sample.rows.map(r=>r.icon),['card-enhanced','card-greater','card-bullet','card-bullet','card-temper-greater']);
  assert.deepEqual(sample.rows.map(r=>r.roll),['+20','8%','+2,800','+1,450','+2,000']);
  assert.deepEqual(sample.rows[0].runs.slice(0,2),[['roll-prefix','+'],['roll-master','20']]);
  sample.desktop.forEach(([key,colour,url],i)=>{
    assert.equal(key,sample.rows[i].icon);
    assert.ok(url.includes('/'+key));
    assert.equal(colour,i?'rgb(139, 139, 246)':'rgb(249, 143, 10)');
  });
  assert.deepEqual(sample.desktopBoost,['rgb(224, 168, 240)',...Array(4).fill('rgb(237, 239, 19)')]);
  assert.equal(sample.category,'card-temper-defensive');
  assert.deepEqual(sample.absent,Array(5).fill('roll-neutral'));
  assert.deepEqual(sample.noBonus,sample.absent);
  assert.ok(sample.ambiguous.every(row=>!['card-masterwork','card-enhanced'].includes(row.icon)));
  for(const tones of sample.boosted)assert.deepEqual(tones,['roll-lilac',...Array(4).fill('roll-yellow')]);
  for(const tones of sample.unknown)assert.deepEqual(tones,sample.absent);
  await page.evaluate(({build,variant})=>{show(build,variant,1,true,null);gameText={}},session);
  await page.click('#gear-key');
  assert.equal(await search.inputValue(),'');
  await search.fill('强效 精造');
  assert.equal(await rows.innerText(),'Masterworked greater affix');
  await page.setViewportSize({width:380,height:480});
  await search.fill('');
  assert.equal(await legend.evaluate(el=>el.scrollWidth<=el.clientWidth),true);
});
