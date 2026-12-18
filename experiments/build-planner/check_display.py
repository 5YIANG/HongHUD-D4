from playwright.sync_api import sync_playwright
from collections import Counter
import sys

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": int(sys.argv[1]), "height": int(sys.argv[2])} if len(sys.argv)>1 else {"width":1182,"height":974})
    page.goto("http://127.0.0.1:4178/")
    page.wait_for_function("document.fonts.status==='loaded'")
    totals = Counter()
    problems = Counter()
    for hero in range(8):
        for section in range(5):
            results = page.evaluate(r"""([hero,section])=>{
              const choose=(key,i)=>document.querySelector('[data-'+key+'="'+i+'"]').click();
              if(!section) choose("hero",hero);
              choose("page",section);
              const rows=[],seen=new Set();
              for(const stage of (section?[1]:[0,2,1])){
              if(!section)choose("stage",stage);
              for(const btn of document.querySelectorAll(section?".spot":".target[data-id]")){
                if(!btn.getClientRects().length)continue;
                const kind=btn.className.replace(/ active| focusNode/g,"");
                if(section && seen.has(kind)) continue;
                seen.add(kind);
                openTip(btn,true);
                const tip=document.querySelector('#tip'), inner=tip.querySelector('.inner'),
                  cs=getComputedStyle(inner),tiles=cs.getPropertyValue('--cap').match(/data:image[^")]+/g)||[],
                  r=tip.getBoundingClientRect(),title=inner.querySelector("h2").textContent,errors=[];
                if((tip.matches(".myth,.legend,.rare,.blue,.unique,.set") || tiles.length) && (tiles.length!==9 || tiles.some(t=>!cs.backgroundImage.includes(t)))) errors.push("texture");
                if(!section && btn.dataset.id==="c5" && stage===0 &&
                   (!tip.matches(".myth") || !inner.innerText.includes("神话暗金神符")))errors.push("charm quality");
                if(tip.matches(".set") && [...inner.querySelectorAll(".partIcon")]
                   .some(icon=>icon.getBoundingClientRect().left - icon.parentNode.getBoundingClientRect().left > 5)) errors.push("part alignment");
                if(r.bottom>innerHeight||r.right>innerWidth||r.left<0||r.top<0)errors.push("bounds");
                if(tip.querySelector(".medal").getBoundingClientRect().top<0) errors.push("medal");
                if(inner.scrollWidth>inner.clientWidth+2)errors.push("width");
                if(/undefined|NaN|\[object Object\]/.test(inner.innerText))errors.push("value");
                if(/◇|〔待定〕/.test(inner.innerText))errors.push("pending");
                if(!tip.querySelector(".medal img")?.src.startsWith("data:image")) errors.push("image");
                if(tip.classList.contains("equipment")){
                  const m=tip.querySelector('.medal').getBoundingClientRect();
                  for(const e of inner.querySelectorAll('h2,.type,.ilevel')){
                    const range=document.createRange();range.selectNodeContents(e);
                    if([...range.getClientRects()].some(t=>t.right>m.left && t.top<m.bottom && t.bottom>m.top)) errors.push("overlap");
                  }
                }
                rows.push([tip.classList[0],title,errors]);
                closeTip();
              }
              }
              return rows;
            }""",[hero,section])
            assert results, (hero,section)
            for kind,title,issues in results:
                totals[section,kind]+=1
                problems.update((issue,title) for issue in issues)
    print(sum(totals.values()),totals,problems.most_common(15))
    assert not problems, problems
    browser.close()
