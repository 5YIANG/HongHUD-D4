const {test}=require("node:test");
const assert=require("node:assert/strict");
const {importBuild}=require("./import_fixture.cjs");
const source=require("../baselines/mercenary-11.json");
const url=source.url, mercenary=source.plans.find(b=>b.bd==="25BM").choices[4];
function store(choice=mercenary) {
    return {data:{d4_build_test:{data:{is_public:true,char:"Barbarian",
        variants:[{name:"one",skillOrder:["keep"],mercenary:choice}]}}},dataUrls:{zhCN_mercenary:url}};
}
function directory() {
    const {members,opportunities}=structuredClone(source.catalog);
    return {mecenaries:members.map(({nodes,...m})=>m),
        skills:members.flatMap(m=>m.nodes.map(n=>n.skill)),
        skillTree:members.flatMap(m=>m.nodes.map(({skill,...n})=>({...n,mercenary:m.key}))),
        opportunity:opportunities};
}
test("mercenary query is optional and keeps the original revision, owner and choices",async()=>{
    const requests=[];
    const {build}=await importBuild(store(),"test",undefined,async (uri,{credentials,redirect})=>{
        requests.push(uri);
        assert.equal(credentials,"omit"); assert.equal(redirect,"error");
        return {ok:true,json:directory};
    });
    assert.deepEqual(requests,[url]);
    assert.deepEqual(build.mercenaryCatalog,source.catalog);
    assert.deepEqual(build.variants[0].source.mercenary,mercenary);
    assert.equal(build.source.catalogs.mercenary,url);
    const cached=store();
    cached.data.zhCN_mercenary=directory();
    const second=await importBuild(cached,"test",undefined,async u=>requests.push(u));
    assert.deepEqual(second.build.mercenaryCatalog,source.catalog);
    assert.equal(requests.length,1);
});
test("empty plans, absent urls, foreign owners and duplicate skills cannot create a target",async()=>{
    const empty=store({}), urls=[];
    const noFetch=async u=>urls.push(u);
    const a=(await importBuild(empty,"test",undefined,noFetch)).build;
    assert.equal(a.mercenaryCatalog,undefined);
    assert.deepEqual(a.variants[0].source.mercenary,{});
    const missing=store();
    delete missing.dataUrls.zhCN_mercenary;
    const b=(await importBuild(missing,"test",undefined,noFetch)).build;
    assert.equal(b.mercenaryCatalog,undefined);
    assert(b.source.issues.some(i=>i.includes("佣兵")));
    for(const mutate of [r=>r.skills.push(r.skills[0]),r=>r.skills[0].char="another"]){
        const local=store();
        local.data.zhCN_mercenary=directory();
        mutate(local.data.zhCN_mercenary);
        const {build}=await importBuild(local,"test",undefined,noFetch);
        assert.equal(build.mercenaryCatalog,undefined);
        assert.deepEqual(build.variants[0].source.mercenary,mercenary);
        assert(build.source.issues.some(i=>i.includes("佣兵")));
    }
    assert.deepEqual(urls,[]);
});
test("an oversized optional directory is dropped before the raw plan",async()=>{
    const input=store();
    input.data.zhCN_mercenary=directory();
    input.data.zhCN_mercenary.skills[0].name="x".repeat(4_000_000);
    const {build}=await importBuild(input,"test");
    assert.equal(build.mercenaryCatalog,undefined);
    assert.deepEqual(build.variants[0].source.mercenary,mercenary);
    assert(build.source.issues.includes("佣兵目录超过导入大小限制"));
});
