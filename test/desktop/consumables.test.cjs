const {test}=require("node:test");
const assert=require("node:assert/strict");
const {importBuild}=require("./import_fixture.cjs");

test("elixirs are kept per variant without copying a catalog or a sibling's array",async()=>{
    const unknown={key:"unknown",icon:70441696}; // Deliberately synthetic.
    const rows=[{elixirs:[unknown,unknown]}, {elixirs:[]}, {}, {elixirs:null}, {elixirs:unknown}];
    const variants=rows.map((v,i)=>({name:String(i),...v}));
    const store={data:{d4_build_test:{data:{is_public:true,char:"Barbarian",elixirs:[unknown],variants}},
        zhCN_elixir:[unknown]},dataUrls:{zhCN_elixir:"https://cloudstorage.d2core.com/data/d4/73552/elixir_zhCN.json"}};
    const calls=[];
    const {build}=await importBuild(store,"test",undefined,async u=>calls.push(u));
    for(const [i,v] of build.variants.entries()){
        assert.equal(Object.hasOwn(v.source,"elixirs"),Object.hasOwn(rows[i],"elixirs"));
        assert.deepEqual(v.source.elixirs,rows[i].elixirs);
    }
    assert.equal(build.elixirs,undefined);
    assert.equal(build.elixirCatalog,undefined);
    assert.deepEqual(calls,[]);
});
