// Loaded only by preview-panel.mjs, before the unchanged WebView panel script.
(() => {
  const get = async (path) => {
    const response = await fetch(path);
    if (!response.ok) throw Error(path + " " + response.status);
    return response;
  };
  async function watch() {
    try {
      const next = await (await get("/revision")).json();
      if (next.page !== previewRevision.page) {
        if (typeof build !== "undefined" && build)
          sessionStorage.setItem(
            "panel-reload",
            JSON.stringify({ bd: build.bd, variantIndex, category }),
          );
        location.reload();
        return;
      }
      if (next.css !== previewRevision.css) {
        document.querySelector("style").textContent = await (
          await get("/style")
        ).text();
        previewRevision.css = next.css;
      }
    } catch {
      /* Retry while the dev server restarts or an editor replaces a file. */
    }
    setTimeout(watch, 600);
  }
  watch();

  const settings = {
    enabled: false,
    maxMb: 2,
    path: "浏览器预览 · 不写入文件",
    hellwyrmAvailable: true,
  };
  const settingKeys = {
    perf_telemetry: "enabled",
    diagnostics_max_mb: "maxMb",
    always_show_affix_details: "alwaysShowDetails",
    hellwyrm_minimap: "hellwyrmMinimap",
    hellwyrm_world: "hellwyrmWorld",
  };
  let boss = { lead: 0, sound: false, pinned: false };
  const now = () => Math.floor(Date.now() / 1000);
  const next = now() + 1800;
  let alertUntil = 0;
  const tick = () => bossTick(now(), next, 12600, null, now() < alertUntil);
  let visible = true;
  function status() {
    runtime({ variant: variantIndex, visible, state: "idle" });
    setEngine("neutral", "浏览器预览 · 未连接游戏");
  }
  function load(b, i) {
    const plans = {};
    for (const branch of b.warplanCatalog || []) {
      const ids = new Set(branch.nodes.map((n) => String(n.id)));
      plans[branch.key] = b.variants.map((v) => {
        const raw = v.source?.warplan?.[branch.key];
        return raw
          ? Object.fromEntries(
              Object.entries(raw).filter(
                ([id, n]) => ids.has(id) && Number.isFinite(n),
              ),
            )
          : null;
      });
    }
    const entry=library.get(b.bd);
    const projected=b===entry.latest && entry.plans;
    show(b, i, 1, true, null, projected ? entry.hints : [], projected || plans);
    library.get(b.bd).variant=i;
    renderShelf();
    status();
  }
  async function ready() {
    const [catalogs, snapshot] = await Promise.all(
      ["/catalogs", "/snapshot"].map(async (path) => (await get(path)).json()),
    );
    loadCatalogs(...catalogs);
    const saved = JSON.parse(sessionStorage.getItem("panel-reload") || "null");
    sessionStorage.removeItem("panel-reload");
    for(const {build:b,variant:v,hints,plans} of [snapshot,...(snapshot.library||[])]){
      library.set(b.bd,{build:b,latest:b,variant:v,hints,plans,history:[],starred:false});
    }
    if(location.search.includes('compare')){
      const old=await (await get('/previous')).json();
      if(old.build.bd===snapshot.build.bd)previous=old;
    }
    if(previous)library.get(snapshot.build.bd).history.push(previous);
    const entry=library.get(saved?.bd)||library.get(snapshot.build.bd);
    const b=entry.build,same=saved?.bd===b.bd;
    const i=same?saved.variantIndex:entry.variant;
    load(b,b.variants[i]?i:0);
    if (same && Object.hasOwn(pages, saved.category)) browse(saved.category);
    diagnosticsSettings(settings);
    bossSettings(boss.lead, boss.sound, null, boss.pinned);
    tick();
    setInterval(tick, 1000);
    window.addEventListener("keydown", (e) => {
      if (e.key === "F9" && !e.repeat) {
        e.preventDefault();
        visible = !visible;
        status();
      }
    });
  }
  let ticket=0,previous;
  const library=new Map();
  function renderShelf(){
    setShelf([...library.values()].filter(e=>!e.removed).map(({build:b,variant:i,note,starred})=>({
      id:b.bd,title:b.title,class:b.class,variant:i,name:b.variants[i].name,
      season:b.source?.season,complete:!b.source?.issues?.length,note,starred
    })));
  }
  function dispatch(cmd) {
    if (cmd.ready)
      return ready().catch((e) => {
        console.error(e);
        feedback("预览数据加载失败，请查看控制台。", false, true);
      });
    if (cmd.variant != null) {
      library.get(build.bd).variant=cmd.variant;
      selected(cmd.variant);
      status();
    } else if (cmd.core_affix) {
      const keys = new Set(build.coreAffixes);
      if (cmd.checked) keys.add(cmd.core_affix);
      else keys.delete(cmd.core_affix);
      coreUpdated(cmd.bd, [...keys]);
    } else if (cmd.guide) {
      const entry=library.get(cmd.guide);
      if(!entry)return;
      const {history}=entry;
      if(cmd.action==="history")historyList(cmd.guide,history.map((h,i)=>({stamp:h.stamp||Number(h.build.source.revision),revision:h.build.source.revision,variant:h.variant,name:h.build.variants[h.variant].name})));
      else if(cmd.action==="version"){
        const old=history.find(h=>(h.stamp||Number(h.build.source.revision))===cmd.stamp);
        if(old)previewGuide(++ticket,old.build,old.variant,false,true,entry.build,entry.variant,true);
      }else if(cmd.action==="source")window.open("https://www.d2core.com/d4/planner?bd="+encodeURIComponent(cmd.guide),"_blank","noopener");
      else if(cmd.action==="open")load(entry.build,entry.variant);
      else {
        if(cmd.action==="note")entry.note=cmd.text;
        if(cmd.action==="star" || cmd.action==="move"){
          const rows=[...library].filter(([key])=>key!==cmd.guide);
          const i=cmd.anchor?rows.findIndex(([key])=>key===cmd.anchor)+Number(cmd.after):
            rows.filter(([,item])=>item.starred).length;
          entry.starred=cmd.on;
          rows.splice(i,0,[cmd.guide,entry]);
          library.clear();
          for(const [key,item] of rows)library.set(key,item);
        }
        if(cmd.action==="forget" && cmd.guide!==build.bd){
          entry.removed=true;
          removedGuide(cmd.guide);
        }
        if(cmd.action==="undo")entry.removed=false;
        renderShelf();
      }
    } else if (cmd.update) {
      updateStatus({ state: "error", message: "浏览器预览不执行更新。" });
    } else if (cmd.boss) {
      if (cmd.boss === "preview") alertUntil = now() + 5;
      else boss = cmd.boss;
      bossSettings(boss.lead, boss.sound, null, boss.pinned);
      tick();
    } else if (cmd.cancel_import) {
      ticket++;
    } else if (cmd.paste_guide) {
      feedback("请在输入框按 Ctrl + V 粘贴链接。",false,true);
    } else if (cmd.offer_ticket != null) {
      if(cmd.offer_ticket!==ticket)return;
      if(cmd.choose_index==null)return dismissOffer();
      const next=offeredGuide.b,entry=library.get(next.bd);
      entry.removed=false;
      if(cmd.favorite_only){
        entry.starred=true;
        renderShelf();
        return importDone('已在预览中收藏，未修改本机攻略库');
      }
      if(next!==entry.build){
        entry.history.unshift({build:entry.build,variant:entry.variant,stamp:Date.now()});
        entry.history.length=Math.min(entry.history.length,10);
      }
      entry.build=next;
      entry.variant=cmd.choose_index;
      if(cmd.save_update){
        renderShelf();
        importDone('已保存预览版本');
      }else load(next,entry.variant);
      updateBadge(next.bd,next!==entry.latest);
    } else if (cmd.refresh || cmd.import) {
      const url=cmd.import?.startsWith('https:')?new URL(cmd.import):null;
      const id=(url?url.searchParams.get('bd'):cmd.import)||build.bd;
      const entry=library.get(id);
      if(!entry)return feedback("该编号不在网页预览库中，请使用桌面端联网导入。",false,true);
      const {build:b,latest,variant:v}=entry;
      const i=url?.searchParams.has('var')?Number(url.searchParams.get('var'))-1:v;
      if(!b.variants[i])return feedback("该方案不存在，请检查链接。",false,true);
      if(cmd.refresh||cmd.online){
        if(b===latest)return importDone('当前已是网页预览的最新缓存');
        updateBadge(id,true);
        return previewGuide(++ticket,latest,i,false,true,b,v);
      }
      previewGuide(++ticket,b,i,!entry.removed,false);
    } else {
      for (const [key, value] of Object.entries(cmd))
        if (Object.hasOwn(settingKeys, key)) settings[settingKeys[key]] = value;
      diagnosticsSettings(settings);
    }
  }
  window.ipc = { postMessage: (message) => dispatch(JSON.parse(message)) };
})();
