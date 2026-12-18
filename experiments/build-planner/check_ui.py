"""Exercise the built local preview without contacting the game."""

from playwright.sync_api import sync_playwright

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": 1440, "height": 1050})
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.goto("http://127.0.0.1:4178/")
    page.set_default_timeout(3000)

    def click(attr, i):
        page.locator(f'[data-{attr}="{i}"]').first.evaluate("el=>el.click()")
        assert not errors, errors

    def check():
        page.evaluate(
            "async()=>{await Promise.all([...document.images].map(im=>im.decode()))}"
        )
        assert not errors, errors
        assert not page.locator('img[src="undefined"]').count()

    for hero in range(8):
        click("hero", hero)
        for section in range(5):
            click("page", section)
            check()
            assert not page.locator("#parameters, [data-param], [data-manual]").count()
            if section == 0:
                assert not page.locator(".gear small,.runes,.extras").count()
                assert page.evaluate("""() => {
                    const rect = selector => document.querySelector(selector).getBoundingClientRect();
                    const hot = rect('.hot'), row = document.querySelector('.hot .mechanicsRow')?.getBoundingClientRect(), scene = rect('.scene');
                    const skills = [...document.querySelectorAll('.hot .skill')];
                    const middle = (skills[0].getBoundingClientRect().left +
                        skills.at(-1).getBoundingClientRect().right)/2;
                    return Math.abs(middle - scene.x - scene.width/2) < 1 &&
                        (!row || (row.left >= skills.at(-1).getBoundingClientRect().right &&
                          row.right <= hot.right + 1 && row.top >= hot.top && row.bottom <= hot.bottom + 1)) &&
                        [...document.querySelectorAll('.scene .gear')].every(gear => {
                            const a = gear.querySelector('.frame').getBoundingClientRect();
                            const b = gear.querySelector('strong').getBoundingClientRect();
                            return Math.abs(a.top - b.top) < 1;
                        });
                }"""), hero
                # A valid --cap alone does not prove the nine tiles survived the cascade.
                if hero == 1:
                    for selector in (".gear.myth", '[data-id="center"]', '[data-id="c0"]'):
                        page.locator(selector).first.evaluate("el=>el.click()")
                        check()
                        assert page.evaluate("""() => {
                            const style = getComputedStyle(document.querySelector('#tip .inner'));
                            const tiles = style.getPropertyValue('--cap').match(/data:image[^")]+/g);
                            return tiles?.length === 9 && tiles.every(t => style.backgroundImage.includes(t));
                        }"""), selector
                        if selector == ".gear.myth":
                            assert "先祖神话暗金双手剑" in page.locator("#tip .type").inner_text()
                        page.keyboard.press("Escape")
                    assert page.locator(".mechanic").count() == 1
                    assert page.locator(".mechanic").get_attribute("aria-label") == "长柄武器专精"
                for stage in (0, 2, 1):
                    click("stage", stage)
                    check()
                    assert page.locator(".hot .mechanicsRow button").count() == [2,1,5,1,3,1,1,1][hero]
                    assert not page.locator(".side .mechanicsRow").count()
                    assert page.evaluate("""() => [...document.querySelectorAll('.mechanicsRow button')].every(b=>{
                        const r=b.getBoundingClientRect(), p=b.closest('.hot').getBoundingClientRect();
                        return r.left >= document.querySelector('.hot .skill:nth-child(6)').getBoundingClientRect().right &&
                            r.right <= p.right && r.bottom <= p.bottom;
                    })""")
            if section == 1:
                assert page.locator(".spot.hub").count() == 6
                if hero == 2:
                    assert page.locator(".spot.formNode").count() == 37
                    assert page.evaluate("""() => {
                        const nodes = client.planner.trees.Druid.nodes;
                        return nodes.every((n,i) => {
                          if (!n.formLayer) return !n.transparentCenter;
                          const img = document.querySelector('.spot[data-id="n'+i+'"] img');
                          return img && [n.formLayer.idle, n.formLayer.claimed]
                            .some(key => img.src === images[key]) &&
                            img.src !== images[n.icon] && img.naturalWidth === 200;
                        });
                    }""")
                    for node_id in (720, 721, 1066):
                        index = page.evaluate(
                            "id => client.planner.trees.Druid.nodes.findIndex(n => n.id === id)",
                            node_id,
                        )
                        click("id", "n" + str(index))
                        for delta, state in [(1, "claimed"), (-1, "idle")]:
                            click("change", delta)
                            check()
                            assert page.evaluate("""([i,state]) => {
                                const key = client.planner.trees.Druid.nodes[i].formLayer[state];
                                return document.querySelector('.spot[data-id="n'+i+'"] img').src === images[key]
                                  && document.querySelector('#tip .medal img').src === images[key];
                            }""", [index, state])
                        page.keyboard.press("Escape")
            if section == 2:
                assert page.locator(".pgHead, body.wide, #budget").count() == 0
                assert page.locator(".pgGem.assigned").count() == 5
                assert page.locator(".pgLevel").inner_text() == "300"
                assert page.locator(".board b").count() == 5
                assert "第 2 盘" in page.locator(".board b").nth(1).inner_text()
                spent = page.locator("#spent").inner_text()
                click("op", "refund")
                assert page.locator("#spent").inner_text() == "已花费 0 点"
                assert page.locator("#remain").inner_text() == "342 点"
                click("op", "refund")
                assert page.locator("#spent").inner_text() == spent
                page.locator(".pgSearch summary").click()
                click("word", "力量")
                hits = page.locator(".spot.match").count()
                assert hits > 0
                click("word", "智力")
                assert page.locator(".spot.match").count() <= hits
                page.locator("#pgAll").uncheck()
                assert page.locator(".spot.match").count() >= hits
                click("op", "clear")
                assert page.locator(".spot.match").count() == 0
                page.locator(".pgSearch summary").click()
                if hero == 1:
                    gem = page.locator(".pgGem:not(.assigned)").first
                    name = gem.get_attribute("aria-label")
                    gem.hover()
                    page.wait_for_selector("#tip h2")
                    assert name in page.locator("#tip h2").inner_text()
                    gem.click()
                    assert page.locator("#glyph").input_value() == name
                    click("tab", 1)
                    page.locator(".pgConfig summary").click()
                    page.locator("[data-op=rotate]").click()
                    page.locator(".pgConfig summary").click()
                    assert "旋转 1 次" in page.locator(".board b").nth(1).inner_text()
                    assert "90°" in page.locator("[data-op=rotate]").inner_text()
                    page.locator(".pgConfig summary").click()
                check()
            if section in (3, 4) and hero == 0:
                for i in range(4 if section == 3 else 9):
                    click("tab", i)
                    check()
                    if section == 4:
                        assert page.evaluate(
                            "getComputedStyle(document.querySelector('#viewport')).backgroundImage.includes(images[data.trees['Warplans_'+warKeys["
                            + str(i)
                            + "]].background])"
                        )
            el = page.locator(
                ".gear"
                if section == 0
                else ".spot.hub"
                if section != 2
                else ".spot.glyph"
            ).first
            el.evaluate("el=>el.click()")
            check()
            assert page.locator("#tip").inner_text().strip()
            page.keyboard.press("Escape")
        print(hero, "passed", flush=True)
    # Local preview only.
    click("hero", 1)
    click("page", 0)
    page.locator(".gear.myth").first.evaluate("e => e.click()")
    assert not page.locator("#tip .equipped, #tip .technical").count()
    assert "+110 全属性" in page.locator("#tip").inner_text()
    page.keyboard.press("Escape")
    click("hero", 5)
    page.locator('[aria-label="堡垒"]').first.evaluate("e => e.click()")
    assert "自身荆棘 458 点" in page.locator("#tip").inner_text()
    page.keyboard.press("Escape")
    page.locator(".gear").first.evaluate("el=>el.click()")
    selector = page.locator("#tip select[data-slot]")
    candidate = selector.locator("option:not(:checked):not(:disabled)").first
    name = candidate.inner_text()
    selector.select_option(candidate.get_attribute("value"))
    check()
    assert page.locator("#tip h2").inner_text() == name
    browser.close()
