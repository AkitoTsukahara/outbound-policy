import { Policy, type Observation, type Decision } from '@outbound-policy/core';
import { postJson, type WebhookConfig, type WebhookResult } from '@outbound-policy/core/webhook';

const input: Observation = {client: 'billing', method: 'GET', raw_url: 'https://notify.example/'};
const policy = new Policy(JSON.stringify({
  schema_version: 1, policy_version: 'example', mode: 'enforce', rules: []
}));
const result: Decision = policy.evaluate(input);
policy.close();
if (result.verdict !== 'deny' || result.reason !== 'no_match') throw new Error('unexpected decision');
const send: (config: WebhookConfig, value: unknown) => Promise<WebhookResult> = postJson;
if (typeof send !== 'function') throw new Error('missing webhook export');
