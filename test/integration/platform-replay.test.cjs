const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.resolve(__dirname, '../..');
const load = (name, context) => vm.runInNewContext(fs.readFileSync(path.join(root, 'src/desktop/web', name+'.js'), 'utf8'), context);
const input = process.env.D4_PLATFORM_CAPTURE;

// Replay the public variant fields saved by the desktop, never a logged-in browser session.
test('Whirlwind captures retain every board through both embedded document formats', {skip:!input},async()=>{
  const packed = fs.readFileSync(path.join(root,'data/import-catalog.json.gz')).toString('base64');
  for(const prefix of ['ib_', 'mo_']){
    const file = fs.readdirSync(input).find(f=>f.startsWith(prefix)&&f.endsWith('.json'));
    const {source:{url,platform,season},variants,bd:id,title} = JSON.parse(fs.readFileSync(path.join(input,file)));
    const values = variants.map(v=>v.source.raw);
    const documentData = {
      tags:{data:[{groupSlug:'class',slug:'barbarian'},{groupSlug:'season',name:'Season '+season}]},
      data:{name:title,childrenVariants:variants.map(v=>({id:v.source.raw.id,title:v.name})),
        buildVariants:{values},lootFilter:values[0].lootFilter}
    };
    const build = {shareSlug:new URL(url).pathname.split('/').at(-1),classId:'barbarian',season:String(season),title,variants:values};
    const script = prefix==='mo_'?'window.__PRELOADED_STATE__='+JSON.stringify({userGeneratedDocumentBySlug:{data:documentData}})+';':
      'self.__next_f.push('+JSON.stringify([1,'a:'+JSON.stringify({build})+'\n'])+')';
    const document = {readyState:'complete',title,querySelector:()=>null,querySelectorAll:()=>[{textContent:script}]};
    let result;
    const window = {fetch:()=>assert.fail('unexpected request'),ipc:{postMessage:msg=>{if(msg.startsWith('{'))result=JSON.parse(msg)}}};
    window.top=window;
    const env={document,window,location:new URL(url),URL,setTimeout,TextEncoder,crypto:require('node:crypto').webcrypto,
      Blob,Response,DecompressionStream,atob};
    await load('import/bootstrap',env)({url,id,platform,load:url},load('import/'+platform.toLowerCase(),env),
      load('import/web_catalog',env),load('read_build',env),require('../../src/shared/catalog.json'),packed);
    assert.ok(result?.build,result?.error);
    assert.equal(result.build.variants.length,values.length);
    for(const v of result.build.variants){
      assert.equal(v.totalPoints,83);
      assert.equal(v.paragon.length,5);
      assert.equal(v.paragonTopologyComplete,true);
      assert.equal(Object.keys(v.source.gear).length,12);
      assert.equal(Object.keys(v.source.mercenary.spentMap).length,5);
      if(prefix==='mo_'){
        assert.equal(result.build.warplanCatalog.find(b=>b.key==='Warplans_General').maxPoints,12);
        assert.equal(v.source.mercenary.opportunity,'Barbarian_Whirlwind');
        assert.equal(v.source.equipSkills.find(s=>s.key==='barbarian_whirlwind').arsenal,'blunt');
        assert.equal(Object.values(v.source.warplan.Warplans_Undercity).reduce((a,b)=>a+b,0),7);
      }
    }
    const rows=result.build.variants.flatMap(v=>Object.values(v.source.gear));
    if(prefix==='ib_'){
      assert.deepEqual(result.build.source.issues,[]);
      assert.equal(result.build.gearEffects.aspect.Affix_legendary_druid_049_x2.id,2542658);
      assert.equal(result.build.gearEffects.aspect.Affix_legendary_druid_114_x2.id,2542976);
      assert.equal(result.build.gearEffects.uniqueItem['2HSword_Unique_Generic_001'].id,223271);
      assert.equal(rows.flatMap(g=>g.mods).find(m=>m.name==='CritChance').value,0.08);
      assert.equal(rows.flatMap(g=>g.mods).find(m=>m.name==='Tempered_Damage_Generic_Type_Physical_Tier2').value,0.2);
    }else{
      assert.equal(rows.flatMap(g=>g.gemTypes||[]).filter(Boolean).length,43);
      const family=rows.flatMap(g=>g.mods).find(m=>m.family===2736495953);
      assert.equal(family.label,'武器伤害');
      assert.equal(family.name,undefined);
      assert.equal(rows.filter(g=>!g.itemType).length,7);
    }
    console.log(platform,result.build.source.issues);
    if(process.env.D4_PLATFORM_OUTPUT){
      const dest=path.join(process.env.D4_PLATFORM_OUTPUT,file);
      assert.notEqual(path.resolve(dest),path.resolve(input,file));
      fs.writeFileSync(dest,JSON.stringify(result.build));
    }
  }
});

test('Mobalytics inline planners survive without recommendation cards from main',async()=>{
  const url='https://mobalytics.gg/diablo-4/builds/barbarian-whirl-wind-barb';
  const inline='https://mobalytics.gg/diablo-4/builds/barbarian-whirlwind-leveling-barb';
  const card='https://mobalytics.gg/diablo-4/builds/warlock-dread-claws';
  const body={querySelectorAll:()=>[inline,card,url].map(href=>({
    href,closest:q=>q.startsWith('p,')?href!==card:q==='article,li',querySelector:()=>href===card
  }))};
  const document={title:'Whirlwind',readyState:'complete',querySelector:q=>q==='main'?body:null};
  const window={fetch:()=>{},ipc:{postMessage:assert.fail}};
  window.top=window;
  const env={document,window,location:new URL(url),URL,setTimeout,Blob,Response,DecompressionStream,atob};
  let related;
  await load('import/bootstrap',env)({url,load:url,platform:'Mobalytics'},async()=>({variants:[]}),
    ()=>({}),(_id,_icons,_external,{build})=>{related=build.related},null,require('node:zlib').gzipSync('{}').toString('base64'));
  assert.deepEqual(Array.from(related),[inline]);
});

test('article discovery keeps only supported build links from the body',async()=>{
  let result;
  const url='https://maxroll.gg/d4/build-guides/example';
  const link='https://maxroll.gg/d4/planner/abc';
  const body={querySelectorAll:()=>[link,link,'https://evil.example/d4/planner/abc','https://d4builds.gg/builds/demo/?var=0',
      'https://maxroll.gg/d4/planner/recommended'].map(href=>({href,closest:()=>href.endsWith('recommended')}))};
  const window={ipc:{postMessage:s=>{result=JSON.parse(s)}}};
  window.top=window;
  const document={title:'Guide',readyState:'complete',querySelector:q=>q.includes('article')?body:null};
  await load('import/bootstrap',{window,document,location:new URL(url),URL,setTimeout:f=>f()})({url,load:url,article:true,platform:'Maxroll'});
  assert.deepEqual(result,{links:[link,'https://d4builds.gg/builds/demo/?var=0']});
});
