const assert = require("node:assert/strict");
const src = require("node:fs")
  .readFileSync(__dirname + "/HongHUD.html", "utf8")
  .split("<script>")[1]
  .split("</script>")[0]
  .split("const defs =")[0];
new Function(
  "document",
  "assert",
  src +
    `
let hero=0,stage=1;
const section=s=>s,rich=s=>s;
syncStats();
for(let i=0;i<9;i++){
 assert.doesNotMatch(warInfo(i)+trackBar(4,i)+trackText(4,i,profile()),/undefined|NaN/);
 if(i<4)assert.doesNotMatch(mercInfo(i)+trackBar(3,i)+trackText(3,i,profile()),/undefined|NaN/);
}
const plan={...live,track:{Warplans_Pit:3,Warplans_General:2}};
assert.equal(refund(7,plan),8900);
assert.equal(refund(8,{...live,track:{Warplans_Seasonal_General:100}}),500000);
for(const [id,n] of Object.entries(data.nodes))if(n.key.includes("_Rare_")){
 assert.ok(mathData.nodeGates[id]?.length);
 for(let i=0;i<5;i++)assert.doesNotMatch(requirementRows(mathData.nodeGates[id],i),/undefined|NaN/);
}
assert.match(requirementRows(mathData.nodeGates[671196],2),/380/);
assert.match(glyphDetails("破坏"),/敏捷.*25/);
for(const name of Object.keys(data.glyphsByHero[hero]))assert.doesNotMatch(glyphDetails(name),/undefined|NaN/);
for(const item of Object.values(client.items))assert.doesNotMatch(gearSources(item.record)+itemSource(item.record),/undefined|NaN/);
assert.match(client.items.Gloves_Barb_001.desc,/75 – 90/);
for(hero of roles.keys())for(stage of [0,1,2]){
 syncStats();
 for(const [k,t] of Object.entries(data.trees)){
 if(k!==role().tree&&!k.startsWith("Mercenary_")&&!k.startsWith("Warplans_"))continue;
 for(const n of t.nodes)if(n.power){
 const d=describe(n.power,1,n.mod);
 assert.doesNotMatch(powerSource(n),/undefined|NaN/);
 if(!n.parent&&live.powers[n.power])assert.doesNotMatch(nextSkill(n,{base:1,level:1},n.max),/待定|undefined|NaN/);
 if(k.startsWith("Warplans_"))for(let r=1;r<=n.max;r++)assert.doesNotMatch(describe(n.power,r).desc,/待定|undefined|NaN/);
 assert.doesNotMatch(d.desc+d.enchant,/◇|NaN|undefined/,n.name)
 assert.doesNotMatch(d.desc,/待定/,n.name);
 }}
 for(const item of Object.values(client.items))assert.doesNotMatch(item.desc||"",/◇|待定|NaN/);

 assert.ok(skills[role().focus].calc.level>0);
 assert.equal(boardsForHero().length,10);
 if(hero>=2){
   const active=activeMechanics(live);
   assert.equal(active.length,[0,0,5,1,3,1,1,1][hero]);
   if(hero===2)assert.equal(new Set(active.map(k=>k.split("_")[2])).size,4);
   if(hero===4)assert.equal(new Set(active.map(k=>role().army[k].unit)).size,3);
   assert(Number.isFinite(live.hp)&&Number.isFinite(live.speed));
   const first=role().mechanics[0];
   const selections={2:{boons:[first]},3:{spec:0},4:{sacrifices:[first]},5:{bastionRank:0},6:{oath:first},7:{shardPower:first}};
   assert.deepEqual(activeMechanics({...live,...selections[hero]}),hero===5?[]:[first]);
 }
 for(const k of role().mechanics||[]){
 assert.ok(images[k]);
 const x=describe(k).desc;
 assert.ok(x&&!x.includes("undefined"));
 assert.doesNotMatch(x,/待定|NaN/);
 }
 assert.doesNotMatch(client.effects[hero].join(""),/待定|NaN|undefined/);
 for(let j=1;j<=5;j++)assert.ok(images["charm"+hero+j]);
 for(const id of role().options.flat())assert.ok(images[id]&&client.items[id].desc,id);
}
hero=0;stage=1;syncStats();
assert.match(skills.球状闪电.calc.desc,/3,480/);
assert.match(client.items.pride.desc,/4 秒/);
assert.match(skills.地狱狂潮.calc.desc,/400%/);
profile().roll=0;
profile().bonuses["1HFocus_Sorc_100"]=3;
syncStats();
assert.equal(skills.球状闪电.calc.level,8);
assert.match(client.items.pride.desc,/80%/);
profile().disabled.add("1HFocus_Sorc_100");
syncStats();
assert.equal(skills.球状闪电.calc.level,5);
assert.match(skills.球状闪电.calc.desc,/1,740 × 1 = 1,740/);
const armor=mods=>interpreter(live,"Sorcerer_IceArmor",1,mods).run("SF_0");
assert.ok(Math.abs(armor({Upgrade1:1})/armor({})-1.2)<1e-6);
hero=1;const tree=data.trees.Barbarian;
const ranks=defaultRanks(tree.nodes,tree.edges);
states.set("1/1/1/0",ranks);
syncStats();
assert.match(skills.旋风斩.calc.desc,/13.2点/);
ranks[tree.nodes.findIndex(n=>n.parent==="旋风斩"&&n.modKey==="Upgrade2")]=1;
profile().stats["Boots/怒气消耗减免"]=0;
syncStats();
assert.match(skills.旋风斩.calc.desc,/25点/);
assert.match(skills.旋风斩.calc.desc,/2.66/);
profile().disabled.add("Gloves_Barb_001");
syncStats();
assert.match(skills.旋风斩.calc.desc,/× 1.4 /);
assert.throws(()=>compile("1;console.log(0)"));
assert.match(describe("Paladin_Oath_Zealot").desc,/45%/);
hero=0;stage=1;profiles.clear();syncStats();
assert.equal(glyphRadius(24),3);
assert.equal(glyphRadius(25),4);
assert.equal(glyphRadius(50),5);
assert.equal(glyphState("破坏").scalar.toFixed(1),"24.1");
assert.equal(glyphState("破坏").legend.toFixed(1),"20.0");
assert.notEqual(data.glyphsByHero[0].利用.id,data.glyphsByHero[1].利用.id);
const ids=new Set();
for(hero of roles.keys()){
  for (const [name,ref] of Object.entries(data.glyphsByHero[hero])){
    ids.add(ref.id);
    for(const level of [1,25,50,150]){
      profile().glyphLevels[name]=level;
      live={...live,...profile(),fields:[]};
      const html=glyphDetails(name);
      assert.doesNotMatch(html,/undefined|NaN|◇/);
      if(!["变形者"].includes(name))assert.doesNotMatch(html,/待定/);
    }
  }
  const pref={boards:[0,1,3,2,5],glyphs:role().glyphs.slice()};
  prefs.set(hero+"/1/2",pref);
  const points=Array(2500).fill(1);
  states.set(hero+"/1/2/0-1-3-2-5",points);
  syncStats();
  assert.ok(live.panel.every(Number.isFinite));
  assert.ok(live.fields.every(g=>g.active&&live.glyphs.has(g.extra.key)));
  for(const id of Object.keys(mathData.nodePower))assert.doesNotMatch(describe(mathData.nodePower[id]).desc,/待定|NaN/);
  if(hero===5)assert.ok(live.boardThorns>0);
  const before=live.panel.slice();
  points.fill(0);
  syncStats();
  assert.equal(live.glyphs.size,0);
  if(hero===5)assert.equal(live.boardThorns,0);
  assert.ok(live.panel.every((x,i)=>x<before[i]));
  const gearPanel=live.panel.slice();
  currentGear().forEach(([k])=>profile().disabled.add(k));
  syncStats();
  assert.ok(live.panel.some((x,i)=>x<gearPanel[i]));
  if(hero===4){
    const bone=l=>interpreter(live,"Necromancer_BonePrison",l).field("pet_health:BoneWall");
    assert.equal(bone(1),Math.round(live.hp*.3));
    assert.equal(bone(2),Math.round(live.hp*.6));
  }
}
assert.equal(ids.size,160);
assert.deepEqual(Object.keys(mathData.glyphClasses).filter(id=>!ids.has(+id)),['2479231']);
for(const [id,stats] of Object.entries(mathData.nodeStats)){
 if(stats.length)assert.doesNotMatch(nodeDetails({nodeId:id,board:0}),/待定|NaN|undefined/);
 for(const r of stats)assert.ok(Number.isFinite(nodeAmount(r)));
}
hero=1;stage=1;profiles.clear();syncStats();
const gf="2HSword_Generic_001",four=live.panel.slice();
assert.equal(statValue(live,gf,"全属性"),110);
profile().disabled.add(gf);syncStats();
assert.deepEqual(four.map((n,i)=>n-live.panel[i]),[110,110,110,110]);
profile().disabled.delete(gf);
profile().stats[gf+"/全属性"]=151;syncStats();
assert.deepEqual(live.panel.map((n,i)=>n-four[i]),[41,41,41,41]);
profile().items[9]="Sword";syncStats();
assert.ok(!currentGear()[9][1].includes("全属性"));
profile().items[9]=gf;syncStats();
assert.ok(currentGear()[9][1].includes("全属性"));
hero=5;syncStats();
const ring=currentGear().find(([k])=>client.items[k].name==="饮伤者")[0];
assert.equal(live.gearThorns,1);
assert.match(describe(bastionKey).desc,/自身荆棘 458 点/);
profile().roll=0;syncStats();
assert.equal(live.gearThorns,.8);
profile().disabled.add(ring);syncStats();
assert.equal(live.gearThorns,0);
profile().disabled.delete(ring);
profile().bastionRank=3;
syncStats();
assert.equal(mathData.flatStats.playerDamage.byLevel.length,200);
assert.equal(thornsFactor(live),1526.3204345703125);
assert.equal(interpreter(live,bastionKey,1).run("SF_3"),457.8961486816406);
assert.match(describe(bastionKey).desc,/自身荆棘 1,374 点/);
const testB=bastionBreakdown({...live,boardThorns:2},3);
assert.equal(thornsLabel(testB.total,testB.factor),"5,647");
assert.equal(thornsLabel(testB.protectedTotal,testB.factor),"6,777");
assert.equal(bastionBreakdown(live,0).skillPoints,0);
assert.equal(interpreter(live,"ParagonGlyph_101",1).run("SF_1"),11447.4033203125);
assert.equal(interpreter(live,"Warlock_ArchDemon",1).run("SF_20"),1499.60986328125);
for(const [lv,points] of [[1,45],[30,143],[50,436],[70,1374]]){
  profile().warLevel=lv;syncStats();
  assert.equal(Math.round(bastionBreakdown(live,3).skillPoints),points);
}
console.log("Formula checks passed");
`,
)({ querySelector: () => null }, assert);
