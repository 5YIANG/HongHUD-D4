use super::*;

#[test]
fn platform_links_match_external_browser_allowlist() {
    let sites = include_str!("../web/panel.html").split_once("id=\"guide-sites\"").unwrap().1
        .split_once("</nav>").unwrap().0;
    assert_eq!(sites.matches("href=").count(), GUIDE_SITES.len());
    for url in GUIDE_SITES {
        assert!(sites.contains(&format!("href=\"{url}\"")));
    }
}

#[test]
#[ignore = "public sites, WebView2 and D4_LIVE_LINKS (one HTTPS link per line)"]
fn live_platform_imports() -> Result<()> {
    use tao::platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows};
    let home = TestHome::new();
    let mut events = EventLoopBuilder::<Action>::with_user_event().with_any_thread(true).build();
    let window = WindowBuilder::new().with_visible(false).build(&events)?;
    let mut context = WebContext::new(Some(home.0.join("webview")));
    let links = std::env::var("D4_LIVE_LINKS")?;
    let interactive=std::env::var_os("D4_LIVE_VERIFY").is_some();
    assert!(!links.trim().is_empty());
    let mut failures=Vec::new();
    let mut pending=links.lines().map(Source::parse).collect::<Result<std::collections::VecDeque<_>>>()?;
    let mut ticket=0u64;
    while let Some(site)=pending.pop_front() {
        ticket+=1;
        println!("Reading {}",site.page);
        let _view=source_view(&mut context,&window,events.create_proxy(),ticket,&site)?;
        let deadline=Instant::now()+Duration::from_secs(if interactive {150}else{50});
        let mut ipc=None;
        events.run_return(|event,_,flow| {
            match event {
                Event::UserEvent(Action::Import(t,raw)) if t==ticket=>ipc=Some(raw),
                Event::UserEvent(Action::Verification(t)) if t==ticket=>{
                    println!("{} verification requested",site.label);
                    if interactive {
                        window.set_title(&format!("HongHUD · 网站验证 · {}",site.label));
                        window.set_visible(true);
                    }
                },
                Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>ipc=Some(json!({"error":"verification cancelled"}).to_string()),
                _=>()
            }
            *flow=if ipc.is_some() || Instant::now()>=deadline {ControlFlow::Exit}else{ControlFlow::WaitUntil(deadline)};
        });
        window.set_visible(false);
        let result=(||->Result<()>{
            let raw=ipc.ok_or("WebView timeout")?;
            if site.article {
                let response:Value=serde_json::from_str(&raw)?;
                let links=response["links"].as_array().ok_or_else(||format!("article: {}",response["error"]))?;
                assert!((1..=32).contains(&links.len()));
                for link in links {
                    let mut source=Source::parse(link.as_str().ok_or("invalid link")?)?;
                    assert!(!source.article);
                    source.referring_page=Some(site.page.clone());
                    pending.push_back(source);
                }
                println!("{} article: {}",site.label,response["links"]);
                return Ok(());
            }
            let mut b=build_cache::imported(&home.0,&site.id,&raw)?;
            if let Some(article)=&site.referring_page {
                b["source"]["articleUrl"]=json!(article.as_str());
            }
            if let Some(folder)=std::env::var_os("D4_LIVE_EXPORT") {
                fs::write(PathBuf::from(folder).join(format!("{}.json",site.id)),serde_json::to_vec(&b)?)?;
            }
            let cached=Source::saved(&b)?;
            assert_eq!(cached.id,site.id);
            let i=site.resolve(&b)?.unwrap_or(0);
            let v=&b["variants"][i];
            println!("{}: {} variants, {} points, {} items, {} boards, issues: {}",
                site.label,b["variants"].as_array().unwrap().len(),v["totalPoints"],
                v["source"]["gear"].as_object().map_or(0,|g|g.len()),v["paragon"].as_array().map_or(0,|p|p.len()),b["source"]["issues"]);
            // Require each supplied module, independently of the guide slug.
            let raw=&v["source"]["raw"];
            let populated=|x:&Value| x.as_array().is_some_and(|a|a.iter().any(|e|!e.is_null()))
                || x.as_object().is_some_and(|m|!m.is_empty());
            let (skills,gear,boards)=match site.label {
                "Mobalytics" => {
                    let slots=raw["genericBuilder"]["slots"].as_array().map(Vec::as_slice).unwrap_or_default();
                    let has=|types:&[&str]| slots.iter().any(|s|
                        s["gameEntity"]["type"].as_str().is_some_and(|t|types.contains(&t)));
                    if has(&["seals","charms"]) && !populated(&v["source"]["charms"]) {
                        return Err("Missing seasonal equipment".into());
                    }
                    (populated(&raw["skillTree"]["skills"]),has(&["uniqueItems","aspects"]),populated(&raw["paragon"]["nodes"]))
                }
                "InfinityBuilds" => (populated(&raw["skills"]["skills"]),populated(&raw["gear"]),populated(&raw["paragon"]["activeNodes"])),
                _ => (true,true,true),
            };
            if (skills && v["totalPoints"].as_u64().unwrap_or(0)==0) ||
                (gear && !populated(&v["source"]["gear"])) || (boards && !populated(&v["paragon"]))
                {return Err("Missing core modules".into());}
            build_cache::remember(&home.0,&b,i)?;
            let (saved,index)=shelf::open(&home.0,&site.id).ok_or("cache read failed")?;
            assert_eq!(index,i);
            assert_eq!(saved["source"]["articleUrl"],b["source"]["articleUrl"]);
            assert_eq!(Source::saved(&saved)?.link(&saved,i),site.link(&b,i));
            Ok(())
        })();
        if let Err(e)=result {failures.push(format!("{} {e}",site.page));}
    }
    assert!(failures.is_empty(),"{failures:?}");
    Ok(())
}

#[test]
#[ignore = "five public captures in D4_PLATFORM_REPLAY and WebView2"]
fn platform_panels_offline() -> Result<()> {
    use tao::platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows};
    let home = TestHome::new();
    let dir = PathBuf::from(std::env::var_os("D4_PLATFORM_REPLAY").ok_or("missing captures")?);
    let mut samples = Vec::new();
    let batch = std::env::var_os("D4_S16_REPLAY").is_some();
    let mut expected = 0;
    for file in fs::read_dir(dir)? {
        let path = file?.path();
        if path.extension().is_none_or(|s| s != "json") { continue; }
        let b: Value = serde_json::from_slice(&fs::read(&path)?)?;
        let site = Source::saved(&b)?;
        if batch { assert_eq!(b["source"]["season"], 16, "{}", path.display()); }
        let b = build_cache::imported(&home.0, &site.id, &json!({"build":b}).to_string())?;
        println!("{} checks {}",site.label,b["source"]["issues"]);
        expected += b["variants"].as_array().unwrap().iter().filter(|v| v["totalPoints"].as_u64().unwrap_or(0)>0).count();
        if !batch && site.label!="暗黑核" {
            let parsed: build_data::BuildData=serde_json::from_value(b.clone())?;
            for index in 0..parsed.variants.len() {
                let plan=parsed.mercenary_plan(index).expect("mercenary not projected");
                assert!(!plan.incomplete,"{} variant {} mercenary",site.label,index);
                assert!(plan.support.is_some_and(|s|s.opportunity.is_some()));
                if site.label=="Mobalytics" {
                    assert!(!parsed.class_plan(index).unwrap().incomplete);
                }
            }
        }
        build_cache::remember(&home.0, &b, 0)?;
        let (cached, _) = shelf::open(&home.0, &site.id).ok_or("missing cache")?;
        let (hints, plans) = build_cache::panel_guides(&cached);
        samples.push(json!([cached,hints,plans]));
    }
    if batch { assert!(samples.len()>=5 && expected>0); } else { assert_eq!(samples.len(),5); assert_eq!(expected,19); }
    let mut events = EventLoopBuilder::<Action>::with_user_event().with_any_thread(true).build();
    let window = WindowBuilder::new().with_visible(false).build(&events)?;
    let mut context = WebContext::new(Some(home.0.join("webview")));
    let tx = events.create_proxy();
    let panel = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("hudart".into(), |_, request| panel_art::image(request.uri().path()))
        .with_html(panel_document())
        .with_ipc_handler(move |r| { let _ = tx.send_event(Action::Panel(r.body().clone())); })
        .build(&window)?;
    let deadline = Instant::now()+Duration::from_secs(45+expected as u64);
    // Export the smith fixture's target through the real WebView IPC and session writer.
    let export = std::env::var_os("D4_TARGET_CARD_REPLAY").map(PathBuf::from);
    let mut engine = home.engine();
    let mut fixture = Value::Null;
    if export.is_some() {
        fixture = samples.iter().find(|s|s[0]["bd"]=="25BM").unwrap()[0].clone();
        let mut v = fixture["variants"][4].take();
        let chest = v["gearAffixes"].as_array().unwrap().iter().find(|t|t["slot"]=="胸甲").unwrap().clone();
        v["gearAffixes"] = json!([chest]);
        fixture["variants"] = json!([v]);
        engine.publish(&fixture,0,true)?;
        engine.saved_variant = Some(0);
    }
    let mut result = None;
    events.run_return(|event, _, flow| {
        if let Event::UserEvent(Action::Panel(raw)) = event {
            if raw.contains("\"ready\"") {
                ui(&panel, panel_art::CATALOGS);
                ui(&panel, &format!("window.multiSeasonSample={batch};window.smithFixture={fixture}"));
                let pack = STANDARD.encode(include_bytes!("../../../data/import-enUS.json.gz"));
                ui(&panel, &format!("window.samples={};window.language=loadLanguagePack('{pack}',true)",json!(samples)));
                ui(&panel,r#"(async()=>{
                    let count=0,where='';
                    const rendered=new Set();
                    try {
                        await window.language;
                        if(!gameText)throw Error('English unavailable');
                        for(const [b,hints,plans] of window.samples)for(const [i,v] of b.variants.entries()){
                            where=b.bd+'/'+i;
                            if(!v.totalPoints){
                                if(Object.keys(v.source?.warplan||{}).length){
                                    show(b,i,1,true,null,hints,plans);
                                    browse('warplan');
                                    if(!document.querySelector('.slot.has-plan'))throw Error('war plan only');
                                }
                                continue;
                            }
                            show(b,i,1,true,null,hints,plans);
                            browse('gear');
                            const item=v.gearAffixes?.find(t=>t.labels?.length);
                            if(item&&!rendered.has(b.bd)){
                                const card=await targetPreview(item,b,v);
                                if(!card.grade || !card.rows.some(r=>r.kind==='title') ||
                                    !card.rows.some(r=>r.label) || card.rows.some(r=>r.label&&!item.labels.includes(r.label)))
                                    throw Error('target card');
                                rendered.add(b.bd);
                            }
                            const rows=document.querySelectorAll('.piece');
                            if(rows.length!==Object.keys(v.source.gear).length)throw Error('slots '+rows.length);
                            if(!rows.length && talismanModel(v,b) && ($('talisman').hidden ||
                                $('reader').dataset.mode!=='overview' || $('slots').parentElement.hidden))
                                throw Error('missing standalone talisman');
                            for(const r of rows)r.querySelector('button').click();
                            browse('skills');
                            if(!document.querySelector('.talent.chosen'))throw Error('skill');
                            browse('boards');
                            const gates=document.querySelectorAll('.gate-link').length;
                            if(window.multiSeasonSample && v.paragon.length && !v.paragonTopologyComplete){
                                const partial=v.paragonPartial && $('context-hint').textContent.includes('未配置');
                                if(gates || document.querySelectorAll('#slots .slot').length!==v.paragon.length ||
                                    (!partial && !b.source.issues.some(s=>s.includes('巅峰盘')&&s.includes('连接'))))
                                    throw Error('unconfirmed board fallback');
                            }else if(gates!==(window.multiSeasonSample?Math.max(0,v.paragon.length-1)+
                                v.paragon.reduce((n,p)=>n+Math.max(0,(p.connections?.length||0)-1),0):4))throw Error('gates');
                            browse('merc');
                            browse('warplan');
                            count++;
                        }
                        if(rendered.size<5)throw Error('Missing target previews '+rendered.size);
                        if(window.multiSeasonSample) {
                            const [sample]=window.samples.find(([b])=>b.variants.some(v=>
                                v.paragonTopologyComplete && v.paragon.length>=2 && v.gearAffixes.length>=2));
                            const original=sample.variants.find(v=>v.paragonTopologyComplete &&
                                v.paragon.length>=2 && v.gearAffixes.length>=2);
                            const variants=[2,1,0].map(n=>({...original,source:{gear:{},paragon:{}},
                                gearAffixes:original.gearAffixes.slice(0,n),paragon:original.paragon.slice(0,n),
                                paragonTopologyComplete:n>0}));
                            show({...sample,variants},0,1,true,null);
                            for(const i of [0,1,2,0]){
                                selected(i);
                                browse('gear');
                                if(document.querySelectorAll('.piece').length!==2-i)throw Error('partial gear');
                                browse('boards');
                                if(document.querySelectorAll('.board-plate').length!==2-i ||
                                    document.querySelectorAll('.gate-link').length!==(i===0?1:0) ||
                                    (i===2 && ($('empty').hidden || !$('empty').textContent.includes('未配置'))))
                                    throw Error('partial boards');
                            }
                        }
                        if(window.smithFixture){
                            gameText=null;
                            show(window.smithFixture,0,1,true,null);
                            await cacheTargetCards(1);
                        }
                        send({count});
                    }catch(e){send({error:where+String(e)+e.stack})}
                })()"#);
            } else if raw.starts_with("{\"targetCard\":") {
                assert!(raw.len() <= target_card::ipc_limit());
                target_card::save(&engine,&fixture,&serde_json::from_str(&raw).unwrap());
            } else if raw.contains("\"count\"") || raw.contains("\"error\"") {
                result = Some(raw);
            }
        }
        *flow = if result.is_some() || Instant::now() >= deadline {
            ControlFlow::Exit
        } else { ControlFlow::WaitUntil(deadline) };
    });
    println!("{} builds, {expected} skill variants, result {result:?}",samples.len());
    assert_eq!(result, Some(json!({"count":expected}).to_string()));
    if let Some(dir) = export {
        fs::copy(engine.session.join("target-0.card"),dir.join("target-0.card"))?;
    }
    Ok(())
}

#[test]
#[ignore = "requires a saved local selection and WebView2"]
fn export_benchmark_cards() -> Result<()> {
    use tao::platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows};
    let home = TestHome::new();
    let mut engine = home.engine();
    let dir = PathBuf::from(std::env::var("D4_CARD_EXPORT")?);
    let snapshot: Value = serde_json::from_slice(&fs::read(dir.join("selection.json"))?)?;
    let b = &snapshot["build"];
    let i = snapshot["variant"].as_u64().unwrap() as usize;
    let expected = b["variants"][i]["gearAffixes"].as_array().unwrap().len();
    assert!(expected > 0);
    engine.revision = snapshot["revision"].as_u64().unwrap();
    engine.saved_variant = Some(i);
    let mut events = EventLoopBuilder::<Action>::with_user_event().with_any_thread(true).build();
    let window = WindowBuilder::new().with_visible(false).build(&events)?;
    let mut context = WebContext::new(Some(home.0.join("webview")));
    let tx = events.create_proxy();
    let panel = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("hudart".into(), |_, request| panel_art::image(request.uri().path()))
        .with_html(panel_document())
        .with_ipc_handler(move |r| { let _ = tx.send_event(Action::Panel(r.body().clone())); })
        .build(&window)?;
    let deadline = Instant::now()+Duration::from_secs(80);
    let mut count = 0;
    events.run_return(|event, _, flow| {
        if let Event::UserEvent(Action::Panel(raw)) = event {
            if raw.contains("\"ready\"") {
                ui(&panel, panel_art::CATALOGS);
                ui(&panel, &format!("show({b},{i},1,true,null);cacheTargetCards({})",engine.revision));
            } else if raw.starts_with("{\"targetCard\":") {
                assert!(raw.len() <= target_card::ipc_limit());
                target_card::save(&engine,b,&serde_json::from_str(&raw).unwrap());
                count+=1;
            }
        }
        *flow = if count==expected || Instant::now()>=deadline {
            ControlFlow::Exit
        } else { ControlFlow::WaitUntil(deadline) };
    });
    assert_eq!(count,expected);
    for index in 0..expected {
        let file = format!("target-{index}.card");
        fs::copy(engine.session.join(&file),dir.join(&file))?;
    }
    Ok(())
}

struct TestHome(PathBuf);

impl TestHome {
    fn new() -> Self {
        // Windows can return the same clock tick to parallel test threads.
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("honghud-selection-{}-{nonce}-{sequence}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("session")).unwrap();
        Self(path)
    }
    fn engine(&self) -> Engine {
        Engine {
            root: self.0.clone(),
            home: self.0.clone(),
            session: self.0.join("session"),
            child: None,
            revision: 0,
            key: 0,
            saved_variant: None,
            cache_error: None,
            start_error: None,
        }
    }
    fn selection(&self) -> Value {
        serde_json::from_slice(&fs::read(self.0.join("session/selection.json")).unwrap()).unwrap()
    }
}

impl Drop for TestHome {
    fn drop(&mut self) {
        for name in [
            "last.json",
            "last-complete.json",
            "session/selection.json",
            "core-25BM.json",
        ] {
            let _ = fs::remove_file(self.0.join(name));
        }
        if let Ok(files) = fs::read_dir(self.0.join("guides")) {
            for file in files.flatten() { let _ = fs::remove_file(file.path()); }
            let _ = fs::remove_dir(self.0.join("guides"));
        }
        let _ = fs::remove_dir(self.0.join("session"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn sample() -> Value {
    json!({
        "bd":"25BM","class":"Barbarian","title":"同名测试",
        "source":{"version":1,"revision":"1","season":16,"channel":"ptr","catalogs":{},"issues":[]},
        "variants":[
            {"name":"同名","nodes":[],"totalPoints":0,"source":{"number":1,"skill":{"101":1}}},
            {"name":"同名","nodes":[],"totalPoints":0,"source":{"number":2,"skill":{"102":1}}}
        ]
    })
}

#[test]
fn selection_refresh_does_not_send_an_accidental_show_command() {
    let home = TestHome::new();
    let mut engine = home.engine();
    let mut build = sample();
    engine.publish(&build, 0, true).unwrap();
    assert_eq!(home.selection()["visible"], true);
    build["coreAffixes"] = json!(["力量"]);
    for (variant, new) in [(0, false), (1, false), (0, true)] {
        engine.publish(&build, variant, new).unwrap();
        let snapshot = home.selection();
        assert_eq!(snapshot["variant"], variant);
        assert!(snapshot.get("visible").is_none());
    }
}

#[test]
fn shelf_migrates_legacy_stars_before_the_first_selection_write() {
    let home = TestHome::new();
    let h = &home.0;
    let mut b = sample();
    for id in ["AA","BB","CC"] {
        b["bd"] = json!(id);
        build_cache::remember(h,&b,0).unwrap();
    }
    let dir = h.join("guides");
    fs::remove_file(dir.join("order.json")).unwrap();
    fs::write(dir.join("4242.star"), []).unwrap();
    let first = fs::File::options().write(true).open(dir.join("4141.guide")).unwrap();
    first.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(60)).unwrap();
    drop(first);
    b["bd"] = json!("AA");
    build_cache::remember(h,&b,1).unwrap();
    let cards = shelf::list(h).unwrap();
    assert_eq!(cards.iter().map(|c| c["id"].as_str().unwrap()).collect::<Vec<_>>(), ["BB","CC","AA"]);
    assert_eq!(cards[0]["starred"], true);
    shelf::star(h,"BB",false).unwrap();
    assert_eq!(shelf::list(h).unwrap()[0]["starred"], false);
}

#[test]
fn shelf_manual_order_survives_selection_updates_undo_and_restart() {
    fn sequence(h: &Path) -> Vec<String> {
        shelf::list(h).unwrap().iter().map(|c| {
            format!("{}{}", if c["starred"] == true { "*" } else { "" }, c["id"].as_str().unwrap())
        }).collect()
    }
    if let Some(dir) = std::env::var_os("HONGHUD_TEST_SHELF_REOPEN") {
        let h = Path::new(&dir);
        assert!(build_cache::startup(h).is_some());
        assert_eq!(sequence(h), ["*CC", "*AA", "DD", "BB"]);
        return;
    }
    let home = TestHome::new();
    let h = &home.0;
    let mut b = sample();
    for id in ["AA","BB","CC"] {
        b["bd"] = json!(id);
        build_cache::remember(h,&b,0).unwrap();
    }
    assert_eq!(sequence(h), ["CC","BB","AA"]);
    shelf::reposition(h,"AA",false,Some(("CC",false))).unwrap();
    assert_eq!(sequence(h), ["AA","CC","BB"]);
    shelf::star(h,"AA",true).unwrap();
    shelf::star(h,"BB",true).unwrap();
    assert_eq!(sequence(h), ["*AA","*BB","CC"]);
    shelf::reposition(h,"CC",true,Some(("BB",true))).unwrap();
    shelf::reposition(h,"CC",true,Some(("AA",false))).unwrap();
    shelf::reposition(h,"BB",false,None).unwrap();
    b["bd"] = json!("DD");
    build_cache::remember(h,&b,0).unwrap();
    shelf::reposition(h,"AA",false,Some(("DD",true))).unwrap();
    assert_eq!(sequence(h), ["*CC","DD","AA","BB"]);
    shelf::star(h,"AA",true).unwrap();
    shelf::forget(h,"CC").unwrap();
    shelf::undo(h,"CC").unwrap();
    assert!(shelf::reposition(h,"AA",true,Some(("BB",false))).is_err());
    b["bd"] = json!("BB");
    b["title"] = json!("新标题");
    build_cache::remember(h,&b,1).unwrap();
    assert_eq!(sequence(h), ["*CC","*AA","DD","BB"]);
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "selection_tests::shelf_manual_order_survives_selection_updates_undo_and_restart"])
        .env("HONGHUD_TEST_SHELF_REOPEN",h).output().unwrap();
    let log = String::from_utf8_lossy(&result.stdout);
    assert!(result.status.success() && log.contains("1 passed"), "{log}");
}

#[test]
fn a_partial_guide_never_recovers_another_guide_or_its_highlights() {
    let home = TestHome::new();
    let h = &home.0;
    let full = sample();
    build_cache::remember(h, &full, 1).unwrap();
    assert!(!h.join("last-complete.json").exists());
    atomic(&h.join("last-complete.json"), &json!({"build":full,"variant":1})).unwrap();
    atomic(&h.join("core-25BM.json"), &json!(["护甲值"])).unwrap();
    let mut partial = full.clone();
    partial["bd"] = json!("25bm");
    partial["source"]["issues"] = json!(["部分"]);
    build_cache::remember(h, &partial, 0).unwrap();
    assert_eq!(build_cache::startup(h), Some((partial.clone(), 0)));
    assert!(build_cache::restore(h, &partial).is_none());
    atomic(&shelf::core_path(h, "25bm").unwrap(), &json!(["力量"])).unwrap();
    assert_eq!(shelf::open(h, "25bm").unwrap().0["coreAffixes"], json!(["力量"]));
    assert_eq!(shelf::open(h, "25BM").unwrap().0["coreAffixes"], json!(["护甲值"]));
    atomic(&h.join("last.json"), &json!({"build":partial,"variant":99})).unwrap();
    assert!(build_cache::startup(h).is_none());
    partial["bd"] = full["bd"].clone();
    partial["source"]["platform"] = json!("InfinityBuilds");
    assert!(build_cache::restore(h, &partial).is_none());
}

#[test]
fn shelf_keeps_per_guide_selection_favorites_and_complete_snapshots() {
    let home = TestHome::new();
    let h = &home.0;
    let a = sample();
    let mut b = a.clone();
    b["bd"] = json!("25bm");
    b["class"] = json!("Rogue");
    build_cache::remember(h,&a,1).unwrap();
    shelf::star(h,"25BM",true).unwrap();
    build_cache::remember(h,&b,0).unwrap();
    let cards = shelf::list(h).unwrap();
    assert_eq!(cards.len(),2);
    assert!(cards.iter().any(|c| c["id"]=="25BM" && c["starred"]==true && c["variant"]==1));
    assert!(cards.iter().any(|c| c["class"]=="Rogue" && c["starred"]==false));
    assert_eq!(shelf::open(h,"25BM"),Some((a.clone(),1)));
    let mut partial = a.clone();
    partial["source"]["issues"] = json!(["部分"]);
    build_cache::remember(h,&partial,0).unwrap();
    assert_eq!(build_cache::restore(h,&partial),Some((a.clone(),1)));
    build_cache::remember(h,&a,0).unwrap();
    assert_eq!(shelf::open(h,"25BM"),Some((a,0)));
    shelf::star(h,"25BM",false).unwrap();
    assert_eq!(shelf::list(h).unwrap().len(),2);
    shelf::forget(h,"25bm").unwrap();
    assert_eq!(shelf::list(h).unwrap().len(),1);
    assert!(shelf::open(h,"../last").is_none());
    assert!(shelf::forget(h,"../last").is_err());
    assert!(build_cache::startup(h).is_some());
}

#[test]
fn panel_warplan_guides_distinguish_missing_invalid_and_ambiguous_targets() {
    let mut build = sample();
    let branch = json!({
        "key":"A","name":"战术","maxPoints":3,"rulesVersion":2,"icon":1,"rootIcon":2,
        "nodes":[{"id":1,"type":"root","x":0,"y":0},
                 {"id":2,"name":"奖励","type":"passive","x":1,"y":1,"ranks":3}],
        "edges":[[1,2]]
    });
    build["warplanCatalog"] = json!([branch]);
    build["variants"][0]["source"]["warplan"] = json!({"A":{"2":3}});
    assert_eq!(build_cache::panel_guides(&build).1, json!({"A":[{"2":3},null]}));
    build["variants"][0]["source"]["warplan"]["A"]["2"] = json!(4);
    assert_eq!(build_cache::panel_guides(&build).1, json!({"A":[false,null]}));
    build["warplanCatalog"] = json!([branch,branch]);
    assert_eq!(build_cache::panel_guides(&build).1, json!({}));
}

#[test]
#[ignore = "live public planner, WebView2 and a local D4_IMPORT_PACKAGE with bin and data"]
fn live_webview_selection_and_overlay_acknowledgement() -> Result<()> {
    use tao::platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows};
    let home = TestHome::new();
    let mut engine = home.engine();
    engine.root = PathBuf::from(std::env::var_os("D4_IMPORT_PACKAGE").ok_or("missing package")?);
    assert!(engine.root.join("bin/HongHUD-Overlay.exe").is_file());
    let mut events = EventLoopBuilder::<Action>::with_user_event()
        .with_any_thread(true)
        .build();
    let window = WindowBuilder::new().with_visible(false).build(&events)?;
    let mut context = WebContext::new(Some(home.0.join("webview")));
    for (ticket, link) in [
        "https://www.d2core.com/d4/planner?bd=25BM&var=5",
        "https://www.d2core.com/d4/planner?bd=25Cq&var=4",
    ]
    .into_iter()
    .enumerate()
    {
        let (id, number) = parse_entry(link)?;
        let ticket = ticket as u64;
        let _view = planner_view(&mut context, &window, events.create_proxy(), ticket, &id)?;
        let mut ipc = None;
        let deadline = Instant::now() + Duration::from_secs(50);
        events.run_return(|event, _, flow| {
            if let Event::UserEvent(Action::Import(t, raw)) = event {
                if ticket == t {
                    ipc = Some(raw);
                }
            }
            *flow = if ipc.is_some() || Instant::now() >= deadline {
                ControlFlow::Exit
            } else {
                ControlFlow::WaitUntil(deadline)
            };
        });
        let build = build_cache::imported(&home.0, &id, &ipc.ok_or("WebView timeout")?)?;
        let i = Request::Link(number)
            .resolve(&build, &Value::Null, 0)?
            .unwrap();
        let variant = &build["variants"][i];
        println!(
            "{} var={} revision={} issues={} nodes={} gear={} boards={}",
            id,
            i + 1,
            build["source"]["revision"],
            build["source"]["issues"],
            variant["nodes"].as_array().unwrap().len(),
            variant["gearAffixes"].as_array().unwrap().len(),
            variant["paragon"].as_array().unwrap().len()
        );
        if let Some(plan) = variant["source"]["warplan"].as_object().filter(|p| !p.is_empty()) {
            let catalog = build["warplanCatalog"].as_array().unwrap();
            for key in plan.keys() {
                assert_eq!(catalog.iter().filter(|b| b["key"] == key.as_str()).count(), 1);
            }
            println!("warplan branches={} catalog={}", plan.len(), catalog.len());
        }
        assert!(build_cache::complete(&build));
        assert_eq!(variant["source"]["number"], i + 1);
        engine.select(&build, i, true)?;
        assert_eq!(build_cache::startup(&home.0), Some((build.clone(), i)));
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            if let Some(status) = fs::read(engine.session.join("status.json"))
                .ok()
                .and_then(|s| serde_json::from_slice::<Value>(&s).ok())
                .filter(|s| s["revision"] == engine.revision)
            {
                assert_eq!(status["bd"], id);
                assert_eq!(status["variant"], i);
                assert!(status["error"].is_null(), "{status}");
                println!(
                    "overlay revision={} state={}",
                    engine.revision, status["state"]
                );
                break;
            }
            if Instant::now() >= deadline {
                return Err("overlay timeout".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}

#[test]
fn legacy_cache_starts_offline_without_assuming_a_revision() {
    let home = TestHome::new();
    let legacy: Value = serde_json::from_str(include_str!("../../../data/build_25BM.json")).unwrap();
    atomic(
        &home.0.join("last.json"),
        &json!({"build":legacy,"variant":4}),
    )
    .unwrap();
    let (loaded, index) = build_cache::startup(&home.0).unwrap();
    assert_eq!(index, 4);
    assert_eq!(loaded, legacy);
    assert!(!build_cache::complete(&loaded));
    assert!(build_cache::restore(&home.0, &loaded).is_none());
    assert_eq!(
        Request::Refresh.resolve(&sample(), &loaded, index).unwrap(),
        None
    );
}

#[test]
fn refresh_does_not_rebind_a_reordered_or_renamed_variant() {
    let old = sample();
    assert_eq!(
        Request::Link(None).resolve(&old, &Value::Null, 0).unwrap(),
        None
    );
    assert!(Request::Link(Some(2))
        .resolve(&old, &Value::Null, 0)
        .is_err());
    assert_eq!(Request::Refresh.resolve(&old, &old, 1).unwrap(), Some(1));
    let mut next = old.clone();
    next["variants"][1]["source"]["skill"] = json!({"101":1});
    next["variants"][0]["source"]["skill"] = json!({"102":1});
    assert_eq!(Request::Refresh.resolve(&next, &old, 1).unwrap(), None);
    let mut next = old.clone();
    next["source"]["revision"] = json!("2");
    assert_eq!(Request::Refresh.resolve(&next, &old, 1).unwrap(), None);
    let mut next = old.clone();
    next["source"]["issues"] = json!(["缺少巅峰盘目录"]);
    assert_eq!(Request::Refresh.resolve(&next, &old, 1).unwrap(), None);
}

#[test]
fn only_the_current_import_ticket_can_complete_once() {
    let mut pending = Some(Pending {
        ticket: 5,
        id: "25BM".into(),
        request: Request::Refresh,
        started: Instant::now(),
    });
    assert!(Pending::response(&mut pending, 4).is_none());
    assert_eq!(Pending::response(&mut pending, 5).unwrap().id, "25BM");
    assert!(Pending::response(&mut pending, 5).is_none());
}

#[test]
fn partial_or_failed_import_preserves_the_full_snapshot_and_local_preferences() {
    let home = TestHome::new();
    let mut engine = home.engine();
    let mut full = sample();
    let ipc = json!({"build":full}).to_string();
    let imported = build_cache::imported(&home.0, "25BM", &ipc).unwrap();
    engine.select(&imported, 1, true).unwrap();
    // No overlay executable in the isolated directory. The selected plan remains usable.
    assert!(engine.start_error.is_some());
    assert!(engine.cache_error.is_none());
    let original = home.selection();
    for raw in [r#"{"error":"网络错误"}"#, "null", "[]", "{"] {
        assert!(build_cache::imported(&home.0, "25BM", raw).is_err());
    }
    assert!(build_cache::imported(&home.0, "25Cq", &ipc).is_err());
    assert!(engine.select(&imported, 2, true).is_err());
    assert_eq!(home.selection(), original);
    assert_eq!(build_cache::startup(&home.0), Some((full.clone(), 1)));

    let mut partial = full.clone();
    partial["source"]["issues"] = json!(["未识别装备部位"]);
    partial["variants"][0]["source"]["gear"] = json!({"future":{"name":"同名","id":42}});
    engine.select(&partial, 0, true).unwrap();
    assert_ne!(home.selection()["build_key"], original["build_key"]);
    assert_eq!(home.selection()["build"], partial);
    assert_eq!(build_cache::startup(&home.0), Some((partial.clone(), 0)));
    let key = engine.key;
    engine.select(&partial, 1, false).unwrap();
    assert_eq!(engine.key, key);
    assert_eq!(home.selection()["revision"], 3);
    assert_eq!(build_cache::startup(&home.0), Some((partial, 1)));
    assert_eq!(build_cache::restore(&home.0, &full), Some((full.clone(), 1)));

    atomic(&home.0.join("core-25BM.json"), &json!(["护甲值"])).unwrap();
    full["coreAffixes"] = json!(["护甲值"]);
    atomic(&home.0.join("last.json"), &json!({"build":full,"variant":9})).unwrap();
    assert_eq!(build_cache::startup(&home.0), Some((full, 1)));
    for invalid in [
        json!([]),
        json!({"build":{},"variant":0}),
    ] {
        atomic(&home.0.join("last.json"), &invalid).unwrap();
        assert!(build_cache::startup(&home.0).is_none());
    }
}

#[test]
fn invalid_protocol_and_unsafe_cache_ids_are_rejected() {
    let home = TestHome::new();
    for (path, value) in [
        ("/source/version", json!(2)),
        ("/source/issues", json!(null)),
        ("/variants/1/source/number", json!(1)),
        ("/bd", json!("../other")),
    ] {
        let mut b = sample();
        *b.pointer_mut(path).unwrap() = value;
        let ipc = json!({"build":b,"variant":1});
        atomic(&home.0.join("last.json"), &ipc).unwrap();
        assert!(build_cache::startup(&home.0).is_none());
        assert!(build_cache::imported(&home.0, "25BM", &ipc.to_string()).is_err());
    }
}

#[test]
fn unverified_consumables_preserve_source_and_previous_complete_selection() {
    let home = TestHome::new();
    let mut v = sample();
    let import = |v: &Value| build_cache::imported(&home.0, "25BM", &json!({"build":v}).to_string()).unwrap();
    v["variants"][0]["source"]["elixirs"] = json!([]);
    let valid = import(&v);
    assert!(build_cache::complete(&valid));
    build_cache::remember(&home.0, &valid, 0).unwrap();
    // Synthetic inputs, not an observed schema for the public planner.
    for pending in [json!(["unknown", "unknown"]), json!({"name":"unknown"})] {
        v["variants"][0]["source"]["elixirs"] = pending;
        let partial = import(&v);
        assert_eq!(partial["variants"], v["variants"]);
        assert!(!build_cache::complete(&partial));
        build_cache::remember(&home.0, &partial, 0).unwrap();
        assert_eq!(build_cache::restore(&home.0, &partial), Some((valid.clone(), 0)));
        assert_eq!(build_cache::startup(&home.0), Some((partial, 0)));
    }
}

#[test]
fn incomplete_socket_catalog_cannot_replace_a_complete_selection() {
    let home = TestHome::new();
    let mut raw = sample();
    let gem = json!({"type":"gem","key":"ruby","icon":3});
    raw["variants"][0]["source"]["gear"] =
        json!({"1":{"itemType":"ChestArmor","sockets":[gem,gem]}});
    raw["gearSockets"] = json!({"gems":[{"key":"ruby","name":"红宝石","id":2,"icon":3,"requireLv":30,
        "affixesDesc":["首饰: 抗性","武器: 伤害","防具: 力量"]}]});
    let import = |v: &Value| build_cache::imported(&home.0, "25BM", &json!({"build":v}).to_string()).unwrap();
    let valid = import(&raw);
    assert!(build_cache::complete(&valid));
    build_cache::remember(&home.0, &valid, 0).unwrap();
    raw["gearSockets"]["gems"][0]["icon"] = json!(5);
    let partial = import(&raw);
    assert!(!build_cache::complete(&partial));
    assert_eq!(partial["variants"], valid["variants"]);
    build_cache::remember(&home.0, &partial, 0).unwrap();
    assert_eq!(build_cache::restore(&home.0, &partial), Some((valid, 0)));
    assert_eq!(build_cache::startup(&home.0), Some((partial, 0)));
    raw.as_object_mut().unwrap().remove("gearSockets");
    assert!(!build_cache::complete(&import(&raw)));
    raw["variants"][0]["source"]["charms"] = json!([{"key":"s","type":"HoradricSeal","icon":15}]);
    let partial = import(&raw);
    assert_eq!(partial["source"]["issues"].as_array().unwrap().len(), 2);
}

#[test]
fn mercenary_conflict_keeps_source_and_last_complete_cache() {
    let home = TestHome::new();
    let mut v = sample();
    let raw: Value = serde_json::from_str(include_str!("../../../test/baselines/mercenary-11.json")).unwrap();
    let actual = raw["plans"].as_array().unwrap().iter().find(|p| p["bd"] == "25BM").unwrap();
    v["mercenaryCatalog"] = raw["catalog"].clone();
    v["variants"][0]["source"]["mercenary"] = actual["choices"][4].clone();
    let import = |v: &Value| build_cache::imported(&home.0, "25BM", &json!({"build":v}).to_string()).unwrap();
    let valid = import(&v);
    assert!(build_cache::complete(&valid));
    build_cache::remember(&home.0, &valid, 0).unwrap();
    v["mercenaryCatalog"] = json!(null);
    let partial = import(&v);
    assert!(!build_cache::complete(&partial));
    assert_eq!(valid["variants"], partial["variants"]);
    build_cache::remember(&home.0, &partial, 0).unwrap();
    assert_eq!(build_cache::restore(&home.0, &partial), Some((valid, 0)));
    assert_eq!(build_cache::startup(&home.0), Some((partial, 0)));
}

#[test]
fn class_mechanics_conflict_does_not_displace_complete_cache() {
    let home = TestHome::new();
    let mut v = sample();
    let key = "Barbarian_WeaponExpertise_2HPolearm";
    v["classCatalog"] = json!({"char":"Barbarian","expertise":[
        {"char":"Barbarian","key":key,"name":"长柄武器专精","ranks":10}
    ]});
    v["variants"][0]["source"]["expertise"] = json!([key]);
    let import = |v: &Value| build_cache::imported(&home.0, "25BM", &json!({"build":v}).to_string()).unwrap();
    let valid = import(&v);
    build_cache::remember(&home.0, &valid, 0).unwrap();
    assert!(build_cache::complete(&valid));
    assert_eq!(build_cache::panel_guides(&valid).0, [Some("长柄武器专精".to_owned()), None]);
    v["variants"][0]["source"]["expertise"] = json!([key, key]);
    let bad = import(&v);
    assert!(!build_cache::complete(&bad));
    assert_eq!(build_cache::panel_guides(&bad).0, [None, None]);
    build_cache::remember(&home.0, &bad, 0).unwrap();
    assert_eq!(build_cache::restore(&home.0, &bad), Some((valid, 0)));
    assert_eq!(build_cache::startup(&home.0), Some((bad, 0)));
}

#[test]
#[ignore = "requires Node and the public planner captures in D4_IMPORT_REPLAY"]
fn public_plans_round_trip_through_desktop_selection() {
    let input = std::env::var_os("D4_IMPORT_REPLAY").unwrap();
    let export = std::env::var_os("D4_IMPORT_EXPORT").map(PathBuf::from);
    if let Some(output) = &export {
        fs::create_dir_all(output).unwrap();
    }
    let home = TestHome::new();
    let mut engine = home.engine();
    let mut total = 0;
    let mut sockets = (0usize, 0usize, 0usize);
    // Count references per selected item, not deduplicated catalog records.
    let (mut aspects, mut uniques, mut generic, mut transformed) = (0, 0, 0, 0);
    let (mut seals, mut increments) = (0, 0);
    for id in [
        "25BM", "25Cq", "25GM", "25xz", "25At", "25Ks", "25xA", "26c7", "26b0", "25I3",
    ] {
        let output = Command::new("node")
            .arg("../../test/desktop/import_fixture.cjs")
            .arg(&input)
            .arg(id)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let ipc = String::from_utf8(output.stdout).unwrap();
        assert!(ipc.len() < 4_000_000);
        let build = build_cache::imported(&home.0, id, &ipc).unwrap();
        let count = build["variants"].as_array().unwrap().len();
        let (hints, guides) = build_cache::panel_guides(&build);
        for (key, plans) in guides.as_object().unwrap() {
            for (index, plan) in plans.as_array().unwrap().iter().enumerate() {
                assert_eq!(plan, &build["variants"][index]["source"]["warplan"][key], "{id} {key}");
            }
        }
        assert_eq!(hints.len(), count);
        for n in 1..=count {
            assert_eq!(hints[n - 1].is_none(), id == "25xz" && n == 6);
            let url = format!("https://www.d2core.com/d4/planner?bd={id}&var={n}");
            let (bd, requested) = parse_entry(&url).unwrap();
            assert_eq!(bd, id);
            let i = Request::Link(requested)
                .resolve(&build, &Value::Null, 0)
                .unwrap()
                .unwrap();
            engine.publish(&build, i, n == 1).unwrap();
            engine.remember(&build, i);
            assert!(engine.cache_error.is_none());
            let session = home.selection();
            assert_eq!(session["build"]["variants"][i]["source"]["number"], n);
            assert_eq!(session["build"], build);
            let effects = &session["build"]["gearEffects"];
            let gear = &session["build"]["variants"][i]["source"]["gear"];
            let parsed = serde_json::from_value::<build_data::BuildData>(session["build"].clone()).unwrap().with_item_power();
            let merc = parsed.mercenary_plan(i);
            assert_eq!(merc.is_none(), matches!((id,n), ("25xz",6) | ("26b0",1..=2)));
            if let Some(plan) = merc {
                assert!(!plan.incomplete, "{id} {n}");
                assert_eq!(plan.selected.len(), 5);
            }
            assert_eq!(parsed.unresolved_inserts(), (false, false), "{id} {n}");
            for target in 0..parsed.variants[i].gear_affixes.len() {
                let Some(item) = parsed.gear_sockets(i, target) else { continue; };
                assert_eq!(item.unresolved, 0);
                assert_eq!(gear[item.slot]["sockets"].as_array().unwrap().len(), item.count);
                sockets.0 += usize::from(item.pair.is_some());
                sockets.1 += item.gems.len();
            }
            sockets.2 += (0..7).filter(|&index| parsed.charm_target(i, index).is_some()).count();
            for item in gear.as_object().unwrap().values() {
                if let Some(key) = item["key"].as_str() {
                    let kind = if item["type"] == "legendary" {
                        aspects += 1;
                        "aspect"
                    } else {
                        uniques += 1;
                        "uniqueItem"
                    };
                    assert_eq!(effects[kind][key]["key"], key);
                } else {
                    assert!(item["key"].is_u64());
                    generic += 1;
                }
                if let Some(key) = item["transfiguredAspect"].as_str().filter(|s| !s.is_empty()) {
                    assert_eq!(effects["aspect"][key]["key"], key);
                    transformed += 1;
                }
                if let Some(key) = item["horadric"]["key"].as_str() {
                    let row = &effects["horadric"][key];
                    let set = &effects["itemSets"][row["setKey"].as_str().unwrap()];
                    assert_eq!(row["key"], key);
                    assert!(set["bonuses"].is_array());
                    match row["kind"].as_str() {
                        Some("seal") => {
                            assert_eq!(set["id"], row["condition"]["param"]);
                            seals += 1;
                        }
                        Some("setCount") => increments += 1,
                        _ => panic!("unknown effect {key}"),
                    }
                }
            }
            assert_eq!(session["variant"], i);
            assert_eq!(build_cache::startup(&home.0), Some((build.clone(), i)));
            if let Some(output) = &export {
                fs::copy(
                    home.0.join("session/selection.json"),
                    output.join(format!("{id}-{n}.json")),
                )
                .unwrap();
            }
            total += 1;
        }
        println!(
            "{id} variants={count} bytes={} complete={}",
            ipc.len(),
            build_cache::complete(&build)
        );
    }
    assert_eq!(total, 55);
    assert_eq!(sockets, (93, 375, 318));
    assert_eq!((aspects, uniques, generic, transformed), (330, 160, 40, 30));
    assert_eq!((seals, increments), (88, 91));
}

#[test]
#[ignore = "local WebView2 and D4_IMPORT_EXPORT offline fixtures"]
fn offline_panel_webview() -> Result<()> {
    use tao::platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows};
    let home = TestHome::new();
    let dir = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").ok_or("missing fixtures")?);
    let session: Value = serde_json::from_slice(&fs::read(dir.join("25BM-5.json"))?)?;
    let mut events = EventLoopBuilder::<Action>::with_user_event().with_any_thread(true).build();
    let window = WindowBuilder::new().with_visible(false)
        .with_inner_size(LogicalSize::new(1240.,790.)).build(&events)?;
    let mut context = WebContext::new(Some(home.0.join("webview")));
    let tx = events.create_proxy();
    let panel = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("hudart".into(), |_, request| panel_art::image(request.uri().path()))
        .with_html(panel_document())
        .with_ipc_handler(move |r| { let _ = tx.send_event(Action::Panel(r.body().clone())); })
        .build(&window)?;
    let deadline = Instant::now() + Duration::from_secs(25);
    let mut result = None;
    events.run_return(|event, _, flow| {
        if let Event::UserEvent(Action::Panel(raw)) = event {
            if raw.contains("\"ready\"") {
                ui(&panel, panel_art::CATALOGS);
                show(&panel,&home.engine(),&session["build"],4,true);
                ui(&panel,r#"(async()=>{
                  try {
                    const img = document.querySelector('.emblem img');
                    await img.decode();
                    const rows = document.querySelectorAll('.piece');
                    rows[0].querySelector('button').click();
                    await document.querySelector('.gear-detail img').decode();
                    const proof={pieces:rows.length,affixes:document.querySelectorAll('.piece input').length};
                    document.getElementById('tab-skills').click();
                    await document.querySelector('.art-heading img').decode();
                    if(!document.querySelector('.talent.chosen image')) throw Error('skill');
                    document.getElementById('tab-boards').click();
                    await document.querySelector('.board-jump img').decode();
                    if(document.querySelectorAll('.gate-link').length!==4) throw Error('gates');
                    document.getElementById('tab-warplan').click();
                    if(document.querySelectorAll('#slots .war-chart').length!==9) throw Error('branches');
                    await document.querySelector('.branch-icon').decode();
                    document.querySelector('.gear-detail .map-action').click();
                    await document.querySelector('.war-zoom .plan-node img').decode();
                    document.querySelector('.war-zoom').close();
                    send(proof);
                  } catch(e) {send({error:String(e)})}
                })()"#);
            } else {
                result = Some(raw);
            }
        }
        *flow = if result.is_some() || Instant::now() >= deadline {
            ControlFlow::Exit
        } else { ControlFlow::WaitUntil(deadline) };
    });
    assert_eq!(result.as_deref(), Some(r#"{"pieces":12,"affixes":60}"#));
    Ok(())
}

#[test]
fn bookmark_does_not_activate_or_overwrite_a_complete_plan() {
    let home = TestHome::new();
    let mut active = sample();
    active["bd"] = json!("25At");
    build_cache::remember(&home.0, &active, 0).unwrap();
    let mut saved = sample();
    guide_import::favorite(&home.0, &saved, 1, false).unwrap();
    assert!(shelf::list(&home.0).unwrap().iter().any(|c|c["id"]=="25BM" && c["starred"]==true));
    saved["source"]["issues"] = json!(["partial"]);
    guide_import::favorite(&home.0, &saved, 0, false).unwrap();
    let (b, index) = shelf::open(&home.0, "25BM").unwrap();
    assert!(build_cache::complete(&b));
    assert_eq!(index, 1);
    assert_eq!(build_cache::startup(&home.0).unwrap().0["bd"], "25At");
    assert_eq!(build_cache::restore(&home.0, &active).unwrap().0["bd"], "25At");
    assert!(!home.0.join("session/selection.json").exists());
}

#[test]
#[ignore = "public planner and WebView2, no game or overlay"]
fn live_import_preview_only() -> Result<()> {
    use tao::platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows};
    let id = std::env::var("D4_PREVIEW_BD").unwrap_or_else(|_| "25BM".into());
    assert!(!id.is_empty() && id.len() <= 12 && id.bytes().all(|c| c.is_ascii_alphanumeric()));
    let home = TestHome::new();
    let mut events = EventLoopBuilder::<Action>::with_user_event().with_any_thread(true).build();
    let window = WindowBuilder::new().with_visible(false).build(&events)?;
    let mut context = WebContext::new(Some(home.0.join("webview")));
    let _view = planner_view(&mut context, &window, events.create_proxy(), 1, &id)?;
    let deadline = Instant::now() + Duration::from_secs(50);
    let mut result = None;
    let mut progress = Vec::new();
    events.run_return(|event, _, flow| {
        match event {
            Event::UserEvent(Action::Import(1, raw)) => result = Some(raw),
            Event::UserEvent(Action::ImportProgress(1, text)) => progress.push(text),
            _ => {}
        }
        *flow = if result.is_some() || Instant::now() >= deadline {
            ControlFlow::Exit
        } else {
            ControlFlow::WaitUntil(deadline)
        };
    });
    let b = build_cache::imported(&home.0, &id, &result.ok_or("WebView timeout")?)?;
    assert_eq!(progress.len(), 2);
    guide_import::favorite(&home.0, &b, 0, false)?;
    assert!(shelf::open(&home.0, &id).is_some());
    assert!(build_cache::startup(&home.0).is_none());
    if let Some(folder) = std::env::var_os("D4_PREVIEW_EXPORT") {
        let folder = PathBuf::from(folder);
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(format!("{id}.json")), serde_json::to_vec(&json!({"build":b,"variant":0}))?)?;
        println!("exported {id} {} {} {}", b["class"], b["variants"].as_array().unwrap().len(), b["source"]["issues"]);
    }
    Ok(())
}

#[test]
fn revisions_keep_selection_notes_and_stars_and_allow_undo() {
    let home=TestHome::new();
    let h=&home.0;
    let mut b=sample();
    build_cache::remember(h,&b,0).unwrap();
    shelf::note(h,"25BM","test").unwrap();
    shelf::star(h,"25BM",true).unwrap();
    build_cache::remember(h,&b,1).unwrap();
    assert!(shelf::history(h,"25BM").unwrap().is_empty());
    for i in 2..=13 {
        b["source"]["revision"]=json!(i.to_string());
        build_cache::remember(h,&b,1).unwrap();
    }
    let versions=shelf::history(h,"25BM").unwrap();
    assert_eq!(versions.len(),10);
    let (old,index)=shelf::version(h,"25BM",versions[0]["stamp"].as_u64().unwrap()).unwrap();
    assert_eq!(old["source"]["revision"],"12");
    assert_eq!(index,1);
    build_cache::remember(h,&old,index).unwrap();
    assert_eq!(shelf::history(h,"25BM").unwrap()[0]["revision"],"13");
    shelf::forget(h,"25BM").unwrap();
    assert!(shelf::list(h).unwrap().is_empty());
    shelf::undo(h,"25BM").unwrap();
    let card=&shelf::list(h).unwrap()[0];
    assert_eq!(card["note"],"test");
    assert_eq!(card["starred"],true);
    assert_eq!(guide_import::match_plan(&old,0,&b),None);
    b["variants"][0]["name"]=json!("first");
    let mut reordered=b.clone();
    reordered["variants"].as_array_mut().unwrap().reverse();
    assert_eq!(guide_import::match_plan(&b,0,&reordered),Some(1));
}

#[test]
#[ignore = "Validate exported preview snapshots using the desktop panel projections"]
fn preview_library_projections() -> Result<()> {
    let folder = PathBuf::from(std::env::var_os("D4_PREVIEW_EXPORT").ok_or("missing export folder")?);
    let mut classes = std::collections::BTreeMap::new();
    let mut ids = std::collections::BTreeSet::new();
    for id in std::env::var("PANEL_LIBRARY")?.split(',') {
        assert!(ids.insert(id.to_owned()) && !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric()));
        let snapshot: Value = serde_json::from_slice(&fs::read(folder.join(format!("{id}.json")))?)?;
        let b = &snapshot["build"];
        assert_eq!(b["bd"],id);
        assert!(build_cache::complete(b),"{id}");
        *classes.entry(b["class"].as_str().unwrap().to_owned()).or_insert(0) += 1;
        let (hints, plans) = build_cache::panel_guides(b);
        assert_eq!(hints.len(), b["variants"].as_array().unwrap().len());
        fs::write(folder.join(format!("{id}.panel.json")), serde_json::to_vec(&json!({
            "revision":b["source"]["revision"],"hints":hints,"plans":plans
        }))?)?;
    }
    assert_eq!(classes.len(),8);
    assert!(classes.values().all(|n| *n==2));
    Ok(())
}
