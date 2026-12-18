// Opt-in test against preview-panel.mjs with eight classes and two builds each.
const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
const url='http://127.0.0.1:'+Number(process.env.PANEL_PORT||4180);
(async()=>{
 const browser=await chromium.launch();
 try {
 const p=await browser.newPage({viewport:{width:1440,height:900},locale:'zh-CN'});
 p.setDefaultTimeout(3000);
 const errors=[],missing=new Set();
 p.on('pageerror',e=>errors.push(e.stack));
 p.on('response',r=>{if(r.status()>=400)missing.add(r.url())});
 const {library,...first}=await (await p.request.get(url+'/snapshot')).json();
 const data=[first,...library];
 assert.equal(new Set(data.map(s=>s.build.bd)).size,16);
 const classes=new Set(data.map(s=>s.build.class));
 assert.equal(classes.size,8);
 const click=s=>p.locator(s).first().click(),count=s=>p.locator(s).count();
 await p.goto(url+'/?compare');
 await p.waitForSelector('.guide-open');
 for(const key of classes){
   await p.selectOption('#guide-class',key);
   assert.equal(await count('.guide-open'),2,key);
 }
 await p.selectOption('#guide-class','');
 const total={plans:0,tabs:0,gear:0,skills:0,boards:0,merc:0,warplan:0};
 const open=async id=>{
   await click('.guide-open[title*=" · '+id+' · "]');
   assert.ok((await p.innerText('#source')).includes(' · '+id+' · '),id);
 };
 await click('#boss-btn');
 assert.ok(await p.isVisible('#boss-dialog'));
 await p.keyboard.press('Escape');
 await click('#versions');
 await click('.version-row');
 await click('#offer-use');
 await click('#refresh');
 assert.equal(await p.innerText('#import-title'),'攻略更新对比');
 assert.ok(await count('.diff-row'));
 await click('#offer-use');
 await click('#star-current');
 await click('#only-stars');
 assert.equal(await count('.guide-open'),1);
 await click('#only-stars');
 const other=library[0].build.bd;
 await p.fill('#guide-search',other);
 assert.equal(await count('.guide-open'),1);
 await click('.guide-more');
 await p.fill('[aria-label=攻略备注]','E2E');
 await p.getByText('保存备注',{exact:true}).click();
 await p.fill('#guide-search','');
 assert.equal(await p.locator('.guide-status').filter({hasText:'E2E'}).count(),1);
 await click('#manage');
 await click('.shelf-row:has(.guide-open[title*=" · '+other+' · "]) .shelf-action');
 await click('#confirm-forget');
 assert.equal(await count('.guide-open'),15);
 await click('#import-toast button');
 assert.equal(await count('.guide-open'),16);
 if(await p.getAttribute('#manage','aria-pressed')==='true')await click('#manage');
 await click('#replace');
 await p.fill('#entry','https://www.d2core.com/d4/planner?bd='+other+'&var=2');
 await click('#go');
 await click('#offer-use');
 assert.equal(await p.inputValue('#variants'),'1');
 await open(first.build.bd);
 await open(other);
 assert.equal(await p.inputValue('#variants'),'1');
 console.log('library flows passed');
 const [width,height]=(process.env.E2E_SIZE||'1440x900').split('x').map(Number);
 await p.setViewportSize({width,height});
 for(const {build:b,hints,plans} of data){
   if(await p.isVisible('#shelf-toggle'))await click('#shelf-toggle');
   await open(b.bd);
   assert.equal(await count('#variants option'),b.variants.length);
   for(const [i,v] of b.variants.entries()){
     const label=b.bd+' #'+(i+1);
     await p.selectOption('#variants',String(i));
     assert.equal(await p.inputValue('#variants'),String(i));
     total.plans++;
     for(const tab of ['gear','skills','boards','merc','warplan']){
       await click('#tab-'+tab);
       total.tabs++;
       const state=await p.evaluate(()=>{
         const all=s=>[...document.querySelectorAll(s)];
         return {
           gear:all('.piece .slot').map(e=>e.innerText),
           skills:all('#atlas .talent.chosen').length,
           boards:all('.cell.chosen').length,
           merc:all('.merc-node.chosen').map(e=>e.dataset.key).sort(),
           warplan:all('#slots .war-chart .planned').length,
           overflow:Math.max(document.body.scrollWidth-innerWidth,document.querySelector('main').scrollWidth-document.querySelector('main').clientWidth),
           empty:!document.querySelector('#empty').hidden,
           hint:document.querySelector('#class-hint').innerText
         };
       });
       const check=(condition,what)=>{if(!condition){errors.push(label+' '+tab+' '+what);console.log(errors.at(-1))}};
       check(state.overflow<=1,'overflow '+state.overflow);
       if(tab==='gear'){
         const gear=Object.values(v.source.gear||{}).filter(g=>g?.name);
         check(state.gear.length===gear.length,'count '+state.gear.length+'/'+gear.length);
         const charms=v.source.charms||[];
         check(await count('#talisman button')===charms.filter(x=>x?.key).length,'talisman count');
         if(v.source.equipSkills?.some(Boolean)&&gear.length){
           check((await p.locator('.loadout kbd').allTextContents()).join('')==='1234LR','hotkeys');
           check(await p.isVisible('.loadout-frame'),'skill bar');
         }
         for(const [slot,c] of charms.entries()){
           if(!c?.key)continue;
           const def=b.charmCatalog[slot?'charm':'seal'].find(x=>x.key===c.key);
           const button=p.locator('#talisman button[data-slot="'+slot+'"]');
           check(await button.getAttribute('aria-label')===def.name,'charm '+slot);
           await button.click();
           const card=p.locator('#target-detail');
           check(await card.locator('h3').innerText()===def.name,'name '+slot);
           const text=await card.innerText();
           check(!/未匹配|undefined|NaN|\{\w/.test(text),'content '+slot);
           if(def.set)check(text.includes(b.charmCatalog.itemSets[def.set].name),'set '+slot);
           await p.keyboard.press('Escape');
         }
         if(gear.length){
           total.gear++;
           await click('.piece .slot .slot-name');
           check(await p.isVisible('#target-detail'),'card');
           await p.keyboard.press('Escape');
         }else check(state.empty,'empty');
       }else if(tab==='skills'){
         check(state.skills===v.nodes.length,'count '+state.skills+'/'+v.nodes.length);
         if(hints[i])check(state.hint.includes(hints[i].replace(/\s+/g,' ')),'hint');
         if(!v.nodes.length)check(state.empty,'empty');
         if(v.nodes.length){
           total.skills++;
           await click('.tree-map .map-tools button:last-of-type');
           check(await p.innerText('.scale-meter')==='1.25×','zoom');
           await click('.tree-map .map-tools button:nth-child(2)');
           check(await p.innerText('.scale-meter')==='1×','reset');
         }
       }else if(tab==='boards'){
         const n=v.paragon.reduce((a,b)=>a+b.selected.length,0);
         check(state.boards===n,'points '+state.boards+'/'+n);
         if(n){total.boards++;await click('.board-jump');check(await p.isVisible('.cell-info'),'details')}
       }else if(tab==='merc'){
         const m=v.source.mercenary,keys=Object.keys(m?.spentMap||{}).filter(k=>m.spentMap[k]>0).sort();
         check(state.merc.join()===keys.join(),'path');
         if(m?.primary){
           total.merc++;
           check(!await count('.merc-field .map-tools'),'fixed');
           const target=p.locator('.merc-node').first();
           await target.hover();
           check(await p.isVisible('.node-popover'),'hover');
           await target.click();
           check(await p.isVisible('.merc-detail h3'),'details');
         }else check(state.empty,'empty');
       }else{
         const n=Object.values(plans).reduce((a,list)=>a+Object.keys(list[i]||{}).length,0);
         check(state.warplan===n,'targets '+state.warplan+'/'+n);
         if(n){total.warplan++;await click('.slot.has-plan');check(await p.isVisible('.plan-node'),'details')}
       }
     }
   }
   console.log(b.bd,b.class,b.variants.length,errors.length);
 }
 console.log(width,height,JSON.stringify(total));
 console.log('missing', [...missing].slice(0,20),missing.size);
 console.log('errors',errors.slice(0,20),errors.length);
 assert.equal(errors.length+missing.size,0);
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
