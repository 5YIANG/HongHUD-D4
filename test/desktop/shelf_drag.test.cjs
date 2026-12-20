const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');

// Local Chromium, with the same HTML, styles, script and IPC boundary as the desktop.
if(process.env.D4_SHELF_DRAG) test('shelf pointer drag, both groups, filters and click isolation',async t=>{
  const browser=await require('playwright-core').chromium.launch({headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({viewport:{width:1220,height:820}});
  await page.context().setOffline(true);
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  const read=ext=>fs.readFileSync(path.join(__dirname,'../../src/desktop/web/panel.'+ext),'utf8');
  const js=read('js').replace('/* OVERLAY_STATES */',
    'const overlayStates={};window.sent=[];window.ipc={postMessage(m){sent.push(JSON.parse(m))}};');
  await page.setContent(read('html').replace('/* PANEL_CSS */',read('css')).replace('/* PANEL_JS */',js));
  async function show(stars,others){
    await page.evaluate(([a,b])=>{
      setShelf([...a,...b].map((id,i)=>({id,title:'攻略 '+id,class:'Rogue',starred:a.includes(id),used:i})));
      sent.length=0;
    },[stars,others]);
  }
  const row=id=>page.locator('#guide-list [data-id="'+id+'"]');
  const order=()=>page.locator('#guide-list .shelf-row').evaluateAll(rows=>rows.map(r=>r.dataset.id).join(''));
  const messages=()=>page.evaluate(()=>sent.splice(0));
  async function drag(id,anchor,on,after=false){
    const source=await row(id).boundingBox();
    const x=source.x+65,y=source.y+source.height/2;
    await page.mouse.move(x,y);
    await page.mouse.down();
    await page.mouse.move(x+12,y,{steps:3});
    const target=await (anchor?row(anchor):page.locator('.shelf-drop')).boundingBox();
    await page.mouse.move(x,target.y+target.height*(after ? .8 : .2),{steps:8});
    assert.ok(await page.isVisible(anchor?'.shelf-marker':'.shelf-drop.over'));
    await page.mouse.up();
    const commands=await messages();
    assert.equal(commands.length,1,JSON.stringify(commands));
    const c=commands[0];
    assert.deepEqual([c.action,c.guide,c.anchor,c.on,c.after],['move',id,anchor,on,after]);
    assert.equal(await page.locator('.shelf-ghost,.shelf-marker,.shelf-drop').count(),0);
  }
  await show('AB','CD');
  assert.equal(await order(),'ABCD');
  assert.equal(await page.locator('.shelf-divider').count(),1);
  await row('D').locator('.guide-open').click();
  assert.equal((await messages())[0].action,'open');
  await page.evaluate(()=>{build={bd:'D'};openingId=null;drawShelf();});
  assert.equal(await order(),'ABCD');
  await drag('A','B',true,true);
  await drag('D','C',false);
  await drag('C','B',true);
  await drag('B','D',false,true);
  const source=await row('C').boundingBox();
  await page.mouse.move(source.x+60,source.y+15);
  await page.mouse.down();
  await page.mouse.move(source.x+80,source.y+15,{steps:4});
  await page.keyboard.press('Escape');
  await page.mouse.up();
  assert.deepEqual(await messages(),[]);
  assert.equal(await page.locator('.shelf-ghost').count(),0);
  await show('','ABCD');
  await drag('D',null,true);
  await show('ABCD','');
  await drag('A',null,false);
  await show('A','BCD');
  await page.evaluate(()=>{cards[1].title=cards[3].title='筛选';});
  await page.fill('#guide-search','筛选');
  assert.equal(await order(),'BD');
  await drag('B','D',false,true);
  await page.fill('#guide-search','');
  await row('B').locator('.shelf-action').click();
  assert.equal((await messages())[0].action,'star');
  assert.deepEqual(errors,[]);
});
