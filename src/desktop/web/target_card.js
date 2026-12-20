// Share the same localized strings and source identifiers as the item preview.
// No layout, image fetch, canvas or rasterized card crosses IPC.
function targetPreview(item,guide,v){
  const card=node('aside','','gear-detail preview-item');
  itemCard(item,false,guide,v,card,(key,cls)=>{
    const marker=node('img','',cls);
    marker.dataset.art=key||'';
    return marker;
  });
  const artKey=img=>img?.dataset.art||'';
  const rows=[];
  function emit(line){
    const has=cls=>line.classList.contains(cls);
    if(line.tagName==='IMG'||has('item-lore'))return;
    if(has('item-head')){
      for(const child of line.children)emit(child);
      return;
    }
    const kind=line.tagName==='H3'?'title':line.classList[0]||'item-base';
    let icon=artKey(line.querySelector('img'));
    if(has('core-affix')||has('item-affect'))icon=line.dataset.icon||'';
    const runs=[];
    function walk(n,tone=''){
      if(n.nodeType===3){if(n.data)runs.push([tone,n.data]);return;}
      const color=Array.from(n.classList).find(c=>['roll-prefix','roll-neutral','roll-quality','roll-master','roll-yellow','roll-lilac','interval','temper-label','gold','rune-name'].includes(c));
      for(const part of n.childNodes)walk(part,color||tone);
    }
    walk(line);
    rows.push({kind,icon,runs,label:line.dataset.stat||'',roll:line.querySelector('.roll')?.textContent||'',
      core:!!line.querySelector('input')?.checked,seal:has('seal-line')});
  }
  for(const line of card.firstElementChild.children)emit(line);
  return {grade:card.dataset.grade,art:artKey(card.querySelector('.equipment-mark')),rows};
}
let cardGeneration=0;
async function cacheTargetCards(revision){
  targetRevision=revision;
  const generation=++cardGeneration,guide=build,v=variant(),selectedIndex=variantIndex;
  const equipment=v.gearAffixes||[];
  await Promise.resolve();
  for(let index=0;index<Math.min(equipment.length,32);index++){
    if(generation!==cardGeneration)return;
    try{
      const preview=targetPreview(equipment[index],guide,v);
      send({targetCard:revision,variant:selectedIndex,index,...preview});
    }catch(error){console.warn('Target preview unavailable',index,error);}
  }
}
