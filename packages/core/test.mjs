import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { Policy } from '@akito_tsukahara/outbound-policy';

const [, , cli, root] = process.argv;
assert.equal(createRequire(import.meta.url)('@akito_tsukahara/outbound-policy').Policy, Policy);
const read = name => readFileSync(root + '/' + name, 'utf8');

function compare(path, inputs) {
  const policy = new Policy(read(path));
  const actual = inputs.map(request => policy.evaluate(request));
  policy.close();
  policy.close();
  assert.throws(() => policy.evaluate(inputs[0]), /policy_closed/);
  const native = spawnSync(cli, ['--json', 'evaluate', root + '/' + path, '-'], {
    input: inputs.map(o => JSON.stringify(o)).join('\n'), encoding: 'utf8'
  });
  assert.ok([0, 1, 4].includes(native.status));
  assert.deepEqual(actual, JSON.parse(native.stdout));
  return actual;
}

const cases = JSON.parse(read('fixtures/urls.json'));
const results = compare('fixtures/url-policy.json', cases.map(([raw_url]) =>
  ({ client: 'test', method: 'GET', raw_url })));
assert.deepEqual(results.map(d => d.reason), cases.map(([, expected]) => expected));
const observations = read('fixtures/observations.jsonl').trim().split('\n').map(s => JSON.parse(s));
assert.deepEqual(compare('examples/billing.json', observations).map(d => d.verdict), ['allow', 'deny']);
const ip = ['not_run','incomplete',{complete:['192.0.2.1']},{complete:['192.0.2.1','2001:db8::1']},{complete:['198.51.100.1']}];
const ipCases = ip.map(resolution => ({...observations[0], resolution}));
assert.deepEqual(compare('fixtures/ip-policy.json', ipCases).map(d => d.reason),
  ['needs_resolution','dns_incomplete','explicit_allow','explicit_deny','no_match']);
assert.throws(() => new Policy('{"marker":true}'), /^Error: config_invalid$/);
const policy = new Policy(read('examples/billing.json'));
assert.throws(() => policy.evaluate({marker: 'secret'}), /^Error: invalid_observation$/);
policy.close();
console.log('Installed package matches Rust for',cases.length+observations.length+ip.length,'observations');

import { postJson } from '@akito_tsukahara/outbound-policy/webhook';
const config = {
  binary: process.argv[4],
  profile: root + '/fixtures/webhook.json',
  policy: root + '/fixtures/webhook-policy.json'
};
const installed = JSON.parse(readFileSync('node_modules/@akito_tsukahara/outbound-policy/package.json', 'utf8'));
assert.equal(installed.name, '@akito_tsukahara/outbound-policy');
const version = installed.version;
assert.deepEqual(command(['--version'], '', 0), {version, core:version});
const info = spawnSync(config.binary, ['--version'], {encoding:'utf8'});
assert.equal(info.status, 0);
assert.deepEqual(JSON.parse(info.stdout), {version, core:version, protocol_version:1});
assert.equal(createRequire(import.meta.url)('@akito_tsukahara/outbound-policy/webhook').postJson, postJson);
const reply = await postJson(config, {marker:'secret'});
assert.equal(reply.status, null);
assert.equal(reply.error, 'address_forbidden');
assert.equal(reply.event.outcome, 'not_sent');
assert.ok(!JSON.stringify(reply).includes('secret'));
assert.equal((await postJson({...config, policy:root+'/examples/billing.json'}, {})).error, 'config_invalid');
await assert.rejects(postJson(config, undefined), /invalid_body/);
await assert.rejects(postJson({...config,binary:'relative'}, {}), /invalid_paths/);

const contract = JSON.parse(read('fixtures/conformance.json'));
for (const mode of ['discovery', 'report_only', 'enforce']) {
  const candidate = new Policy(JSON.stringify({...contract.policy, mode}));
  try {
    const decisions = contract.observations.map(o => candidate.evaluate(o));
    assert.deepEqual(decisions, contract.decisions);
    assert.ok(!JSON.stringify(decisions).includes('marker'));
  } finally {
    candidate.close();
  }
}

// Each postJson starts a fresh recorder. Both literal destinations fail before TCP.
const dir = mkdtempSync(process.cwd() + '/records-');
process.on('exit', () => rmSync(dir, {recursive:true, force:true}));
const write = (name, data) => {
  const path = dir + '/' + name;
  writeFileSync(path, Buffer.isBuffer(data) ? data : JSON.stringify(data), {mode:0o600});
  return path;
};
const hookPolicy = JSON.parse(read('fixtures/webhook-policy.json'));
const first = hookPolicy.rules[0];
const second = {...first, id:'other', origin:first.origin + ':8443'};
hookPolicy.rules.push(second);
const policyPath = write('policy.json', hookPolicy);
async function record(rule, alias_key_file) {
  const profile = write('profile.json', {...JSON.parse(read('fixtures/webhook.json')),
    url:rule.origin + '/v1/invoices', alias_key_file});
  const result = await postJson({...config, profile, policy:policyPath}, {marker:'secret'});
  assert.ok(!/secret|127\.0\.0\.1|invoices|kkkkkkkk/.test(JSON.stringify(result)));
  return result;
}
function command(args, input, status) {
  const result = spawnSync(cli, ['--json', ...args], {input, encoding:'utf8'});
  assert.equal(result.status, status, result.stderr + result.stdout);
  if (status !== 2) return JSON.parse(result.stdout);
}
const scope = JSON.parse(read('fixtures/inventory/scope-1.json'));
function collectEvents(op, events, alias_scope, status) {
  const window = {...scope.window, start:events[0].unix_seconds - 100, end:events[0].unix_seconds + 100, alias_scope};
  return command([op, policyPath, write('scope.json', {...scope, window}), '-'],
    events.map(e => JSON.stringify(e)).join('\n'), status);
}
assert.equal(reply.event.destination, 'unknown');
const unknown = collectEvents('inventory', [(await record(first)).event, (await record(second)).event], null, 4);
assert.deepEqual(unknown.rows, []);
assert.equal(unknown.unattributed, 2);
assert.equal(unknown.incomplete, true);
const key = write('key', Buffer.alloc(32,'k'));
const a = await record(first, key);
const b = await record(second, key);
const again = await record(first, key);
assert.equal(a.error, 'address_forbidden');
assert.equal(a.alias_scope, b.alias_scope);
const inventory = collectEvents('inventory', [a.event, b.event, again.event], a.alias_scope, 0);
assert.deepEqual(inventory.rows.map(r => r.counts.total).sort(), [1,2]);
assert.equal(collectEvents('audit', [a.event], a.alias_scope, 1).blocked, 1);
const other = await record(first, write('other', Buffer.alloc(32,'o')));
assert.notEqual(other.alias_scope, a.alias_scope);
collectEvents('inventory', [other.event], a.alias_scope, 2);
assert.equal((await record(first, write('short', Buffer.alloc(31)))).error, 'config_invalid');

for (const version of [1,2]) {
  const failure = {...a.event, schema_version:version, outcome:{failed:'connection_failed'},
    ...version === 1 ? {action:'block', guard_decision:{block:'connection_failed'}, notification:'guard_blocked'}
      : {action:'not_sent', guard_decision:'incomplete', notification:'connection_failed'}};
  const audit = collectEvents('audit', [failure], a.alias_scope, 4);
  assert.deepEqual([audit.denied, audit.blocked, audit.connection_failures], [0,0,1]);
  const snapshot = collectEvents('inventory', [failure], a.alias_scope, 0);
  assert.equal(snapshot.rows[0].counts.connection_failures, 1);
  const current = {policy:readFileSync(policyPath,'utf8'), scope:readFileSync(dir + '/scope.json','utf8'),
    data:JSON.stringify(snapshot)};
  const prior = JSON.parse(current.scope);
  prior.window.end = prior.window.start;
  prior.window.start -= 200;
  const previous = {policy:current.policy, scope:JSON.stringify(prior),
    data:JSON.stringify({...b.event, unix_seconds:prior.window.start})};
  const {report} = command(['ide'], JSON.stringify({op:'review', current, previous}), 0);
  assert.match(report, /接続失敗=1/);
  assert.doesNotMatch(report, /違反|比較不能/);
  current.data = JSON.stringify([a.event]);
  assert.match(command(['ide'], JSON.stringify({op:'review', current, previous}), 0).report, /新規違反/);
}

const mock = scenario => ({...config, binary:root + '/fixtures/mock-webhook.py', profile:'/' + scenario});
for (const [i, [,expected,valid]] of JSON.parse(read('fixtures/webhook-replies.json')).entries()) {
  const result = postJson(mock(i), {});
  if (valid) assert.deepEqual(await result, expected);
  else await assert.rejects(result, /^Error: delivery_unknown$/);
}
for (const mode of ['overflow', 'partial']) {
  await assert.rejects(postJson(mock(mode), {}), /^Error: delivery_unknown$/);
}
await assert.rejects(postJson({...config,binary:dir+'/missing'}, {}), /^Error: adapter_unavailable$/);

// Both children would outlive the adapter deadline without forced termination.
await Promise.all(['stall', 'hang'].map(async mode => {
  const start = performance.now();
  await assert.rejects(postJson(mock(mode), mode === 'stall' ? 'x'.repeat(1000000) : {}), /^Error: delivery_unknown$/);
  assert.ok(performance.now() - start < 25000, 'subprocess exceeded deadline');
}));
