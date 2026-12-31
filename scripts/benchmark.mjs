import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { Policy } from '../packages/core/index.js';

const file = 'examples/billing.json';
const requests = 'fixtures/observations.jsonl';
const text = readFileSync(file,'utf8');
const request = JSON.parse(readFileSync(requests,'utf8').split('\n')[0]);
const policy = new Policy(text);
function measure(label, count, run) {
  run();
  const samples = Array.from({length:21}, () => {
    const start = process.hrtime.bigint();
    for (let i = 0; i < count; i++) run();
    return Number((process.hrtime.bigint() - start) / BigInt(count));
  }).sort((a,b) => a-b);
  console.log(label, 'median', samples[10], 'p95', samples[19], 'ns/op (21 x', count, ')');
}
assert.equal(policy.evaluate(request).verdict, 'allow');
measure('Node/Wasm evaluate', 10000, () => policy.evaluate(request));
policy.close();
measure('CLI process + evaluate two', 1, () => {
  const result = spawnSync(process.argv[2], ['--json', 'evaluate', file, requests]);
  assert.equal(result.status, 1);
  assert.equal(JSON.parse(result.stdout).length, 2);
});
