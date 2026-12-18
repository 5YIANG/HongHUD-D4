// Validate all eight-class graph configurations without launching the desktop client.
const fs = require("node:fs"),
  assert = require("node:assert/strict");
const file = fs.readFileSync(__dirname + "/HongHUD.html", "utf8");
const src = file
  .split("<script>")[1]
  .split("</script>")[0]
  .split("const $ =")[0];
const check = new Function(
  "assert",
  src +
    `
let hero=0, stage=1;
for(hero of roles.keys()){
 for (stage of [0,1,2]){
   page=0;
   const {stateKey}=preparePlan(2);
   const initial=states.get(stateKey);
   assert(Object.keys(initial).length>0);
   assert(spentPoints(initial)<=paragonCap.points, [hero,stage,spentPoints(initial)].join('/'));
   const totals=()=>{const a=[0,0,0,0];paragonStats(profile(),a);return a};
   const before=totals();
   assert(before.every(Number.isFinite)&&before.some(x=>x>0));
   page=2;
   preparePlan(page);
   assert.deepEqual(totals(),before);
   assert.strictEqual(states.get(stateKey),initial);
 }
 stage=1;
 for(page of [1,2,3,4]){
 let total=0;
 for(let tab=0;tab<[0,1,3,4,9][page];tab++){
 const p={tab,boards:tab===2?[0,5,1,2,3]:tab?[0,6,7,8,9]:[0,1,2,3,4],spin:[0,1,2,3,0]};
 const graph=page===2?paragon(p,boardsForHero()):treeGraph(p);
 if(page===1)assert.equal(graph.nodes.filter(n=>n.hub).length,6);
 for(const n of graph.nodes){
 if(!n.name){assert(!n.icon);continue}
 assert(images[n.icon],n.name);
 if(n.hub)continue;
 assert(n.max>0,n.name);
 if(page!==2)assert(n.desc,n.name);
 if(n.kind==="雕文插槽")assert.equal(data.glyphsByHero[hero][n.name].effects.length,3);
 assert(!n.desc.includes("undefined"),n.name);
 total++
 }
 for(const [a,b] of graph.edges)assert(graph.nodes[a]&&graph.nodes[b])
 }
 console.log(hero,page,total)
 if(page!==2)assert.equal(total,[0,[201,192,251,192,184,192,192,192][hero],0,72,146][page])
 }
}
`,
);
check(assert);
