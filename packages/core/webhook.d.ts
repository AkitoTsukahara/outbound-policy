export interface WebhookConfig {
  binary: string;
  profile: string;
  policy: string;
}
export interface WebhookResult {
  status: number | null;
  error: string | null;
  audit_error?: string | null;
  alias_scope?: string | null;
  event?: Record<string, unknown> | null;
}
export function postJson(config: WebhookConfig, value: unknown): Promise<WebhookResult>;
