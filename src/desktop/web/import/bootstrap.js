(async function importPage(options, adapter, webCatalog, project, icons, packed) {
    const {id, platform, url, article, load}=options;
    const origin=new URL(load);
    if (window!==window.top || location.origin!==origin.origin ||
        location.pathname.replace(/\/$/,'')!==origin.pathname.replace(/\/$/,'')) return;
    const send=value=>window.ipc.postMessage(JSON.stringify(value));
    const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
    const ready=new Promise(resolve=>document.readyState!=='loading'?resolve():document.addEventListener('DOMContentLoaded',resolve,{once:true}));

    function links() {
        const out=new Set();
        // Maxroll renders the planner inline. Only inspect this post's own
        // blocks, since related posts also contain valid planner IDs.
        if (article && platform==='Maxroll') {
            const post=window.__remixContext?.state?.loaderData?.['branch-posts']?.post;
            if (post?.slug===origin.pathname.split('/').filter(Boolean).pop() &&
                !post.isPreview && Array.isArray(post.gutenbergBlock)) {
                for (const block of post.gutenbergBlock) {
                    const profile=block?.plannerProfile;
                    if (block?.blockName!=='maxroll/planner-page' || profile?.game!=='d4' || profile.deleted) continue;
                    // Some published guides embed a full, unlisted planner.
                    // Never infer a link from an unpublished stub or a related post.
                    const profiles=profile.data?.profiles;
                    if (profile.public!==true && !(Array.isArray(profiles) && profiles.some(p=>p && !p.hidden))) continue;
                    const match=/^https:\/\/maxroll\.gg\/d4\/planner\/([\w-]{1,64})\/?(#\d+)?$/.exec(block.attributes?.link);
                    if (!match || match[1]!==profile.id) continue;
                    let fragment=match[2]||'';
                    if (!fragment && Array.isArray(profiles) && !profile.data.embeds?.length) {
                        const active=profile.data.activeProfile;
                        if (Number.isInteger(active) && profiles[active] && !profiles[active].hidden)
                            fragment='#'+profiles.slice(0,active+1).filter(p=>p && !p.hidden).length;
                    }
                    out.add('https://maxroll.gg/d4/planner/'+match[1]+fragment);
                    if (out.size>=32) return [...out];
                }
            }
        }
        const root=document.querySelector('article, [itemprop=articleBody]')||document.querySelector('main')||document.body;
        for(const el of root?.querySelectorAll('a[href],iframe[src],[data-planner-id],[data-planner-url]')||[]){
            if(el.closest('nav,aside,footer,header,[role=navigation],[id*=comment i],[class*=related i],[class*=recommend i],[class*=featured i]'))continue;
            // The build page also renders a cross-class feed and test cards inside main.
            // Only accept inline prose, embedded planners or explicit article markup.
            if(platform==='Mobalytics' && !article &&
                !el.closest('p,blockquote,[itemprop=articleBody],iframe,[data-planner-id],[data-planner-url]') &&
                !(el.closest('article,li') && !el.querySelector('img,svg,picture,h2,h3,h4')))continue;
            const href=el.href||el.src||el.dataset.plannerUrl||
                (platform==='Maxroll'&&el.dataset.plannerId?'https://maxroll.gg/d4/planner/'+el.dataset.plannerId:null);
            if (!href) continue;
            try{
                const link=new URL(href,location.href);
                if (link.protocol!=='https:'||link.port||link.username||link.password||link.href.length>1024) continue;
                const site=link.hostname.replace(/^www\./,'')+link.pathname;
                if (site.replace(/\/$/,'')==='maxroll.gg/d4/planner/builds') continue;
                if (/^(maxroll\.gg\/d4\/planner\/[\w-]+|d4builds\.gg\/builds\/[\w-]+|mobalytics\.gg\/diablo-4\/(?:profile\/[\w-]+\/|planner\/)?builds\/[\w-]+|infinitybuilds\.gg\/[\w-]+\/builds\/[\w-]+|d2core\.com\/d4\/planner)\/?$/.test(site))
                    out.add(link.href);
            }catch{}
            if (out.size>=32) break;
        }
        return [...out];
    }

    try {
        await ready;
        if (document.querySelector('#challenge-running,#challenge-stage,[id^=cf-chl-]') ||
            /^(Just a moment|请稍候|请稍等)/i.test(document.title)) {
            window.ipc.postMessage('guide:verify');
            return;
        }
        if (article) {
            // An article is a discovery surface only. Never save its text or follow unrelated links.
            let found=[];
            for(let i=0;i<15;i++){
                const current=links();
                if(current.length && current.length===found.length && i>=3) break;
                found=current;
                await pause(400);
            }
            if(!found.length)throw Error('文章内未找到可识别的公开构筑，请粘贴模拟器链接');
            return send({links:found});
        }
        const bytes=Uint8Array.from(atob(packed),c=>c.charCodeAt(0));
        const stream=new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
        const data=await new Response(stream).json();
        const ctx={url,doc:document,data,fetch:window.fetch.bind(window)};
        if (platform==='Mobalytics'||platform==='InfinityBuilds') ctx.catalog=webCatalog(ctx);
        const build=await adapter(ctx);
        if (!build || !Array.isArray(build.variants)) throw Error('没有可用的公开构筑');
        if (platform==='Mobalytics') {
            // Include only links inside the author's article, not the site's recommendation rails.
            const extra=links().filter(l=>new URL(l).pathname!==origin.pathname);
            if(extra.length)build.related=extra;
        }
        await project(id,icons,true,{data,build,platform,url});
    }catch(e){
        send({error:platform+' · '+String(e?.message||e).slice(0,300)});
    }
})
