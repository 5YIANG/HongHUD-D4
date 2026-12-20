const {test} = require('node:test');
const assert = require('node:assert/strict');
const {readFileSync} = require('node:fs');
const vm = require('node:vm');

const bootstrap = readFileSync(require.resolve('../../src/desktop/web/import/bootstrap.js'), 'utf8');
const slug = 'whirlwind-barbarian-guide';
const url = 'https://maxroll.gg/d4/build-guides/'+slug;
const planner = 'https://maxroll.gg/d4/planner/';
const block = id => ({
    blockName:'maxroll/planner-page', attributes:{link:planner+id+'#3'},
    plannerProfile:{id,game:'d4',public:true}
});

async function discover(post,hrefs=[]) {
    let response;
    const window = {ipc:{postMessage:value=>{response=JSON.parse(value);}},
        __remixContext:{state:{loaderData:{'branch-posts':{post}}}}};
    window.top=window;
    const document = {readyState:'complete',querySelector:()=>null,
        body:{querySelectorAll:()=>hrefs.map(href=>({href,closest:()=>null}))}};
    const run = vm.runInNewContext(bootstrap,{window,document,location:new URL(url),URL,setTimeout:f=>f()});
    await run({platform:'Maxroll',article:true,url,load:url});
    return response;
}

test('Maxroll S16 inline planner retains the article variant and excludes related posts',async()=>{
    const post={slug,gutenbergBlock:[block('n42m2s0u')],relatedPosts:[{plannerId:'if8kax02'}]};
    assert.deepEqual(await discover(post,[planner+'builds']),{links:[planner+'n42m2s0u#3']});
    assert.ok((await discover({...post,slug:'other'})).error);
    assert.ok((await discover({...post,isPreview:true})).error);
});

test('Maxroll keeps separate valid planners and ordinary links, excluding conflicting block data',async()=>{
    const privateBlock=block('hidden');
    privateBlock.plannerProfile.public=false;
    const post={slug,gutenbergBlock:[privateBlock,null,
        {...block('a'),attributes:{link:planner+'b'}},
        {...block('a'),attributes:{link:'https://example.org/d4/planner/a'}},
        block('one'),block('one'),block('two')]};
    assert.deepEqual(await discover(post,[planner+'three']),{
        links:[planner+'one#3',planner+'two#3',planner+'three']
    });
    assert.deepEqual(await discover(undefined,[planner+'old']),{links:[planner+'old']});
});

test('Maxroll published guides may embed a complete unlisted planner without a fragment',async()=>{
    const guide=block('4v2jkg03');
    guide.attributes.link=planner+'4v2jkg03';
    guide.plannerProfile.public=false;
    guide.plannerProfile.data={profiles:[{hidden:true},{name:'Starter'},{name:'Endgame'}],activeProfile:2};
    const post={slug,gutenbergBlock:[guide]};
    assert.deepEqual(await discover(post),{links:[guide.attributes.link+'#2']});
    guide.attributes.link+='#1';
    assert.deepEqual(await discover(post),{links:[guide.attributes.link]});
    guide.plannerProfile.deleted=true;
    assert.ok((await discover(post)).error);
});
