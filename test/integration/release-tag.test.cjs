const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const test = require('node:test');

const root = path.resolve(__dirname,'../..');
const prepare = path.join(root,'scripts/release/prepare-release.cjs');
const files = ['brand/honghud.rc', ...['desktop','overlay'].flatMap(project =>
  ['Cargo.toml','Cargo.lock'].map(file=>'src/'+project+'/'+file))];

function checkout(t) {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(),'HongHUD tag '));
  t.after(()=>fs.rmSync(cwd,{recursive:true,force:true}));
  const output = path.join(cwd,'outputs');
  const env = {...process.env, GITHUB_OUTPUT:output, GIT_CONFIG_NOSYSTEM:'1',
    GIT_CONFIG_GLOBAL:path.join(cwd,'empty.gitconfig')};
  const git = (...args)=>execFileSync('git',args,{cwd,env,encoding:'utf8',stdio:'pipe'}).trim();
  const read = file=>fs.readFileSync(path.join(cwd,file),'utf8');
  const run = (version,event='push')=>execFileSync(process.execPath,[prepare],{
    cwd,stdio:'pipe',env:{...env,GITHUB_EVENT_NAME:event,GITHUB_REF_NAME:event==='push'?version:'main',MANUAL_VERSION:version}
  });
  for (const file of files) {
    fs.mkdirSync(path.dirname(path.join(cwd,file)),{recursive:true});
    fs.copyFileSync(path.join(root,file),path.join(cwd,file));
  }
  git('init','-q','-b','main');
  git('config','user.name','Test');
  git('config','user.email','test@example.invalid');
  git('add','.');
  git('commit','-qm','baseline');
  git('update-ref','refs/remotes/origin/main','HEAD');
  return {cwd,git,read,run};
}

test('annotated release preserves Markdown and changes only the two packages and Windows versions',t=>{
  const {git,read,run} = checkout(t);
  const notes = '## 新版说明\n\n- 第一项\n- 第二项\n\n$HOME ' + '$' + '{{ github.token }}\nnotes=literal';
  git('tag','-a','v1.20.345','--cleanup=verbatim','-m',notes);
  run('v1.20.345');
  assert.equal(read('dist/release-notes.md'),notes+'\n');
  assert.equal(read('outputs'),'tag_object='+git('rev-parse','refs/tags/v1.20.345')+'\nversion=v1.20.345\nstable=true\n');
  for (const file of files.slice(1)) {
    const original = fs.readFileSync(path.join(root,file),'utf8');
    assert.equal(read(file),original.replace(/(name = "honghud-(?:desktop|overlay)"\r?\nversion = ")[^"]+"/,(_, prefix)=>prefix+'1.20.345"'));
  }
  const rc = read('brand/honghud.rc');
  assert.equal(rc.match(/VERSION 1,20,345,0/g).length,2);
  assert.equal(rc.match(/Version", "1\.20\.345"/g).length,2);
});

test('signature block is excluded from the release announcement',t=>{
  const {git,run,read} = checkout(t);
  const block = '-----BEGIN PGP SIGNATURE-----\nfixture\n-----END PGP SIGNATURE-----\n';
  git('tag','-a','v1.2.3','--cleanup=verbatim','-m','## Title\n\nDetails\n'+block);
  run('v1.2.3');
  assert.equal(read('dist/release-notes.md'),'## Title\n\nDetails\n');
});

test('prerelease and manual test builds classify versions without requiring a manual tag',t=>{
  const {git,run,read} = checkout(t);
  git('tag','-a','v0.12.3-rc.1+build.9','-m','Preview');
  run('v0.12.3-rc.1+build.9');
  assert.match(read('outputs'),/stable=false/);
  assert.match(read('src/overlay/Cargo.toml'),/version = "0\.12\.3-rc\.1\+build\.9"/);
  assert.match(read('brand/honghud.rc'),/FILEVERSION 0,12,3,0/);
  const manual = checkout(t);
  manual.run('v1.2.3','workflow_dispatch');
  assert.equal(manual.read('outputs'),'version=v1.2.3\nstable=true\n');
  assert.equal(fs.existsSync(path.join(manual.cwd,'dist/release-notes.md')),false);
});

test('invalid releases stop before modifying the checkout or exporting any data',t=>{
  const {cwd,git,run} = checkout(t);
  git('tag','v1.0.0');
  git('tag','-a','v1.0.1','-m','  ','--cleanup=verbatim');
  git('tag','-a','v1.0.2','-m','old commit');
  assert.throws(()=>run('v1.0.0'),/annotated tag/);
  assert.throws(()=>run('v1.0.1'),/Missing player-facing/);
  for (const bad of ['v1','v01.2.3','v1.2.65536','v1.2.3-01','v1.2.3/branch','v1.2.3\nstable=true']) {
    assert.throws(()=>run(bad,'workflow_dispatch'),/Expected vMAJOR/);
  }
  git('commit','--allow-empty','-qm','next');
  git('tag','-a','v1.0.3','-m','not on main');
  assert.throws(()=>run('v1.0.3'),/only from commits on main/);
  git('update-ref','refs/remotes/origin/main','HEAD');
  assert.throws(()=>run('v1.0.2'),/annotated tag/);
  assert.equal(git('status','--porcelain'),'');
  assert.equal(fs.existsSync(path.join(cwd,'outputs')),false);
});
