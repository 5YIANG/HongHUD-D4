// Only run in the disposable checkout used for a Windows release build.
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');

function git(...args) {
  return execFileSync('git', args, {encoding:'utf8'});
}

function annotation(version) {
  const format = '%(objectname)%00%(objecttype)%00%(tag)%00%(*objectname)%00%(contents:signature)%00%(contents)';
  const [object, type, name, commit, signature, text, ...extra] =
    git('for-each-ref', '--format=' + format, 'refs/tags/' + version).split('\0');
  if (type !== 'tag' || name !== version || extra.length ||
      commit !== git('rev-parse', 'HEAD').trim()) {
    throw Error('Expected an annotated tag pointing directly to the checked-out commit');
  }
  // Keep the subject and Markdown body, but never include a tag signature.
  const message = text.replace(/\n$/, '');
  if (!message.endsWith(signature)) throw Error('Unexpected tag signature boundary');
  const notes = message.slice(0, message.length - signature.length).replace(/\r\n/g, '\n').trim();
  if (!notes) throw Error('Missing player-facing tag annotation');
  return {object, notes};
}

function replaceOnce(text, pattern, value) {
  if (text.match(pattern)?.length !== 1) throw Error('Missing or ambiguous version field: ' + pattern);
  return text.replace(pattern, value);
}

function prepare() {
  const {GITHUB_EVENT_NAME:event, GITHUB_REF_NAME:ref, MANUAL_VERSION, GITHUB_OUTPUT} = process.env;
  if (!GITHUB_OUTPUT || !['push','workflow_dispatch'].includes(event)) throw Error('Expected release workflow');
  const version = event === 'push' ? ref : MANUAL_VERSION;
  // Cargo accepts SemVer. Each numeric Windows version component is a WORD.
  const match = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/.exec(version);
  if (!match || match.slice(1, 4).some(n => Number(n) > 65535) ||
      match[4]?.split('.').some(id => /^0\d+$/.test(id))) {
    throw Error('Expected vMAJOR.MINOR.PATCH with optional SemVer suffix and Windows version fields <= 65535');
  }
  try {
    git('merge-base', '--is-ancestor', 'HEAD', 'refs/remotes/origin/main');
  } catch {
    throw Error('Build releases only from commits on main');
  }
  const tag = event === 'push' ? annotation(version) : null;
  const cargo = version.slice(1);
  const numeric = match.slice(1, 4).join(',') + ',0';
  // Match only the package's own entry. Validate all five files before writing.
  const edits = new Map();
  for (const project of ['desktop','overlay']) {
    for (const file of ['Cargo.toml','Cargo.lock']) {
      const path = 'src/' + project + '/' + file;
      const pattern = new RegExp('^(name = "honghud-' + project + '"\\r?\\nversion = ")[^"]+"', 'gm');
      edits.set(path, replaceOnce(fs.readFileSync(path, 'utf8'), pattern, (_, prefix) => prefix + cargo + '"'));
    }
  }
  const resource = 'brand/honghud.rc';
  let rc = fs.readFileSync(resource, 'utf8');
  for (const key of ['FileVersion','ProductVersion']) {
    rc = replaceOnce(rc, new RegExp('^' + key.toUpperCase() + ' [0-9,]+', 'gm'), key.toUpperCase() + ' ' + numeric);
    rc = replaceOnce(rc, new RegExp('VALUE "' + key + '", "[^"]+"', 'g'), 'VALUE "' + key + '", "' + cargo + '"');
  }
  edits.set(resource, rc);
  for (const [path, text] of edits) fs.writeFileSync(path, text);
  if (tag) {
    fs.mkdirSync('dist', {recursive:true});
    fs.writeFileSync('dist/release-notes.md', tag.notes + '\n');
    fs.appendFileSync(GITHUB_OUTPUT, 'tag_object=' + tag.object + '\n');
  }
  fs.appendFileSync(GITHUB_OUTPUT, 'version=' + version + '\nstable=' + (!match[4] && !match[5]) + '\n');
}

prepare();
