export interface WebhookConfig {
  binary: string;
  profile: string;
  policy: string;
}
export type PreSendError =
  | 'explicit_deny' | 'no_match' | 'invalid_url' | 'invalid_request' | 'parser_mismatch'
  | 'dns_incomplete' | 'address_forbidden' | 'exception_expired' | 'transport_unsupported'
  | 'policy_changed' | 'connection_failed' | 'peer_mismatch' | 'tls_failed' | 'config_invalid';

export type WebhookResult = {
  protocol_version: 1;
  audit_error?: 'audit_failed' | null;
  alias_scope?: string | null;
  event?: Record<string, unknown> | null;
} & (
  | { status: number; error: null }
  | { status: null; error: PreSendError }
  | { status: null; error: 'delivery_unknown' }
);
export function postJson(config: WebhookConfig, value: unknown): Promise<WebhookResult>;
