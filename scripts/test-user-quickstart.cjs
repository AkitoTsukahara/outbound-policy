'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const guide = JSON.parse(fs.readFileSync(path.join(__dirname, '../docs/user-guide/content.json'), 'utf8'));
const version = guide.version;
assert.match(version, /^\d+\.\d+\.\d+$/, 'expected stable version');
const spec = {"crate":"outbound-policy-core","npm":"@akito_tsukahara/outbound-policy","json":"billing.json","variant":"outbound"};
function sections(lang) {
  const page = guide.langs[lang].find(p => p.id === 'quickstart');
  assert.ok(page, lang + ': quickstart must exist');
  return page.sections.map(s => s.blocks.filter(b => b.type === 'code'));
}
const sectionsEn = sections('en');
const sectionsJa = sections('ja');
assert.deepEqual(
  sectionsEn.map(s => s.map(b => [b.lang,b.code])),
  sectionsJa.map(s => s.map(b => [b.lang,b.code])),
  'English/Japanese quickstart code and expected outputs differ'
);
function example(label, lang, install, run) {
  const matches = sectionsEn.filter(s => s.some(b => b.label === label && b.lang === lang));
  assert.equal(matches.length, 1, label + ': expected exactly one example section');
  const blocks = matches[0];
  const block = blocks.find(b => b.label === label && b.lang === lang);
  const commands = blocks.filter(b => b.lang === 'sh').flatMap(b => b.code.split('\n'));
  assert.ok(commands.includes(install), label + ': documented install command/version differs');
  assert.ok(commands.includes(run), label + ': documented run command differs');
  const outputs = blocks.filter(b => b.lang === 'text');
  assert.equal(outputs.length, 1, label + ': exactly one expected output required');
  assert.ok(outputs[0].code.trim(), label + ': empty expected output');
  return { code:block.code, expected:outputs[0].code.trim() };
}
const rust = example('src/main.rs', 'rust', 'cargo add '+spec.crate+'@'+version, 'cargo run');
const js = example('check.mjs', 'js', 'npm install '+spec.npm+'@'+version, 'node check.mjs');
const auxiliary = spec.json ? sectionsEn.flat().find(b=>b.label===spec.json && b.lang==='json') : null;
if (spec.json) assert.ok(auxiliary, 'missing policy JSON');
if (auxiliary) JSON.parse(auxiliary.code);
if (process.argv.includes('--check')) {
  console.log('Bilingual quickstart source, version and expected-output checks passed; no examples executed.');
  process.exit(0);
}
function invoke(cmd, args, cwd, env) {
  const result=spawnSync(cmd, args, {cwd,env,encoding:'utf8',timeout:180000});
  if (result.error || result.status !== 0) {
    // No environment dump or input/response data on failure.
    throw new Error(cmd+' '+args[0]+' failed (status '+String(result.status)+')');
  }
  return result.stdout.trim();
}
function write(dir, file, contents) {
  fs.writeFileSync(path.join(dir,file), contents+'\n');
}
function expect(actual, expected, name) {
  // All output here is from the fixed synthetic guide examples.
  assert.equal(actual, expected, name);
}
const root=fs.mkdtempSync(path.join(os.tmpdir(),'user-guide-'));
try {
  const rustDir=path.join(root,'rust-demo');
  const cargoHome=path.join(root,'cargo-home');
  const cargoEnv={...process.env,CARGO_HOME:cargoHome};
  delete cargoEnv.CARGO_NET_OFFLINE;
  invoke('cargo',['new','--bin','--vcs','none','--name','guide-demo',rustDir],root,cargoEnv);
  // Resolve the specified stable release exactly, rather than silently using a newer compatible release.
  invoke('cargo',['add',spec.crate+'@='+version],rustDir,cargoEnv);
  invoke('cargo',['fetch','--locked'],rustDir,cargoEnv);
  write(rustDir,'src/main.rs',rust.code);
  if(auxiliary) write(rustDir,spec.json,auxiliary.code);
  const runRust=()=>invoke('cargo',['run','--quiet','--locked','--offline'],rustDir,{...cargoEnv,CARGO_NET_OFFLINE:'true'});
  expect(runRust(),rust.expected,'Rust published-package quickstart');
  const policy=JSON.parse(auxiliary.code);
  policy.rules[0].methods=['GET'];
  write(rustDir,spec.json,JSON.stringify(policy));
  expect(runRust(),'POST  Deny  NoMatch\nGET  Allow  ExplicitAllow','Rust reversed policy');
  console.log('Rust public release quickstart passed.');

  const nodeDir=path.join(root,'node-demo');
  fs.mkdirSync(nodeDir);
  const npmEnv={...process.env,npm_config_cache:path.join(root,'npm-cache'),npm_config_userconfig:path.join(root,'npmrc'),npm_config_globalconfig:path.join(root,'npmrc-global')};
  invoke('npm',['init','-y'],nodeDir,npmEnv);
  invoke('npm',['install','--save-exact','--ignore-scripts','--no-audit','--no-fund','--registry=https://registry.npmjs.org',spec.npm+'@'+version],nodeDir,npmEnv);
  const lock=JSON.parse(fs.readFileSync(path.join(nodeDir,'package-lock.json'),'utf8'));
  assert.equal(lock.packages['node_modules/'+spec.npm].version,version,'npm package version');
  write(nodeDir,'check.mjs',js.code);
  if(auxiliary) write(nodeDir,spec.json,auxiliary.code);
  const runNode=()=>invoke('node',['check.mjs'],nodeDir,npmEnv);
  expect(runNode(),js.expected,'Node public release quickstart');
  const nodePolicy=JSON.parse(auxiliary.code);
  nodePolicy.rules[0].methods=['GET'];
  write(nodeDir,spec.json,JSON.stringify(nodePolicy));
  expect(runNode(),'POST deny no_match\nGET allow explicit_allow','Node reversed policy');
  console.log('Node public release quickstart passed.');
} finally {
  fs.rmSync(root,{recursive:true,force:true});
}
