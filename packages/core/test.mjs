import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { Policy } from '@outbound-policy/core';

const [, , cli, root] = process.argv;
assert.equal(createRequire(import.meta.url)('@outbound-policy/core').Policy, Policy);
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

import { postJson } from '@outbound-policy/core/webhook';
const config = {
  binary: process.argv[4],
  profile: root + '/fixtures/webhook.json',
  policy: root + '/fixtures/webhook-policy.json'
};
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
