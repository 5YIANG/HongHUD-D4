//! Embedded, read-only artwork. No remote fallback or file-system paths from the page.
use std::borrow::Cow;
#[cfg(test)]
use crate::panel_assets::{DATA,INDEX};
use wry::http::Response;

pub fn image(path: &str) -> Response<Cow<'static, [u8]>> {
    let key = path.strip_prefix('/').unwrap_or_default();
    let Some(bytes) = crate::panel_assets::get(key) else {
        return Response::builder()
            .status(404)
            .body(Cow::Borrowed(&[][..]))
            .unwrap();
    };
    let mime = if bytes.starts_with(b"wOF2") {
        "font/woff2"
    } else if bytes.starts_with(b"RIFF") {
        "image/webp"
    } else {
        "image/png"
    };
    Response::builder()
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", "*")
        .header("Cache-Control", "private, max-age=3600")
        .body(Cow::Borrowed(bytes))
        .unwrap()
}

// Separate from NavigateToString (2 MB limit). Never send the atlas to the overlay.
pub const CATALOGS: &str = concat!(
    "loadCatalogs(",
    include_str!("../../../data/panel-meta.json"),
    ",",
    include_str!("../../../data/skilltree_zhCN.json"),
    ",",
    include_str!("../../../data/skills_zhCN.json"),
    ",",
    include_str!("../../../data/prisms.json"),
    ")"
);

#[test]
fn offline_art_is_complete_and_local() {
    let mut offset = 0;
    let mut entries: Vec<_> = INDEX.iter().collect();
    entries.sort_by_key(|(_, (start, _, _))| start);
    let mut previous = None;
    for (key, (start, len, _)) in entries {
        // Aliases may reuse an entire blob, never a partial range.
        if previous != Some((*start, *len)) {
            assert_eq!(offset, *start);
            offset += len;
            previous = Some((*start, *len));
        }
        let response = image(&format!("/{key}"));
        assert_eq!(response.status(), 200);
        let bytes = response.body();
        assert!(
            bytes.starts_with(b"\x89PNG")
                || bytes.get(8..12) == Some(b"WEBP")
                || (key.starts_with("font-") && bytes.starts_with(b"wOF2")),
            "{key}"
        );
    }
    assert_eq!(offset, DATA.len());
    let table: serde_json::Value = serde_json::from_str(include_str!("../../../data/prisms.json")).unwrap();
    for item in table["items"].as_array().unwrap() {
        let response = image(&format!("/prism-{}", item["snoItem"]));
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["Content-Type"], "image/webp");
    }
    assert_eq!(image("/prism-0").status(), 404);
    assert_eq!(image("/../panel.pack").status(), 404);
}
// Exercise the embedded panel without starting an overlay or opening the user's profile.
#[test]
#[ignore = "requires WebView2 and D4_PANEL_SESSION pointing to an exported build"]
fn embedded_panel_smoke() {
    use super::*;
    use tao::platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows};
    let file = std::env::var_os("D4_PANEL_SESSION").unwrap();
    let session: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    let b = &session["build"];
    let i = &session["variant"];
    let (hints, plans) = build_cache::panel_guides(b);
    let mut events = EventLoopBuilder::<String>::with_user_event()
        .with_any_thread(true)
        .build();
    let proxy = events.create_proxy();
    let window = WindowBuilder::new()
        .with_visible(false)
        .with_inner_size(LogicalSize::new(1240., 790.))
        .build(&events)
        .unwrap();
    let profile = std::env::temp_dir().join(format!("hud-panel-test-{}", std::process::id()));
    let mut context = WebContext::new(Some(profile));
    let panel = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("hudart".into(), |_, r| image(r.uri().path()))
        .with_html(panel_document())
        .with_ipc_handler(move |r| {
            let _ = proxy.send_event(r.body().clone());
        })
        .build(&window)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut outcome = String::from("timeout");
    events.run_return(|event, _, flow| {
        *flow = ControlFlow::WaitUntil(deadline);
        if let Event::UserEvent(msg) = event {
            if msg.contains("\"ready\":true") {
                ui(&panel, CATALOGS);
                ui(
                    &panel,
                    &format!("show({b},{i},1,true,null,{},{plans})", json!(hints)),
                );
                ui(
                    &panel,
                    r#"(async()=>{
                  try {
                    beginGuide();
                    if(!importDialog.open)throw Error('missing import dialog');
                    previewGuide(99,build,variantIndex,true,false);
                    if($('offer-options').children.length!==build.variants.length)throw Error('missing plans');
                    await Promise.all([...$('offer-options').querySelectorAll('img')].map(x=>x.decode()));
                    const mark=$('offer-options').querySelector('.inventory');
                    if(mark){
                      mark.onpointermove();
                      if(!offerCard.querySelector('.card-body'))throw Error('missing preview card');
                      mark.onpointerleave();
                    }
                    cancelGuide();
                    if(importDialog.open)throw Error('cannot cancel');
                    for(const id of ['gear','skills','boards','merc','warplan']){
                      const tab=document.getElementById('tab-'+id);
                      tab.click();
                      if(tab.getAttribute('aria-selected')!=='true')throw Error(id+' tab');
                      if(id==='gear'&&items(id).length){
                        document.querySelector('.piece .slot').click();
                        await Promise.all(['ItemBody','ItemTitle','ItemLore'].map(f=>document.fonts.load('18px '+f)));
                        if(!document.querySelector('.card-body'))throw Error('missing item card');
                      }
                      const imgs=[...document.querySelectorAll('#reader img,#reader svg image')];
                      if(!imgs.length && items(id).length)throw Error(id+' empty');
                      const urls=new Set(imgs.map(x=>x.src||x.getAttribute('href')));
                      await Promise.all([...urls].map(async src=>{
                        const img=new Image();img.src=src;
                        try{await img.decode()}catch{throw Error(id+' '+src)}
                      }));
                    }
                    send({smoke:'ok'});
                  }catch(e){send({smoke:String(e)})}
                })()"#,
                );
            } else if msg.contains("\"smoke\"") {
                outcome = msg;
                *flow = ControlFlow::Exit;
            }
        }
        if Instant::now() >= deadline {
            *flow = ControlFlow::Exit;
        }
    });
    assert_eq!(outcome, r#"{"smoke":"ok"}"#);
}
