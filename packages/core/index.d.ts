export interface Observation {
  client: string;
  method: string;
  raw_url: string;
  resolution?: 'not_run' | 'incomplete' | { complete: string[] };
}
export interface Decision {
  verdict: 'allow' | 'deny' | 'pending' | 'invalid';
  reason: 'explicit_allow' | 'explicit_deny' | 'no_match' | 'needs_resolution'
    | 'invalid_url' | 'invalid_request' | 'dns_incomplete' | 'parser_mismatch';
  rule_ids: string[];
}
export class Policy {
  constructor(json: string);
  evaluate(observation: Observation): Decision;
  close(): void;
}
