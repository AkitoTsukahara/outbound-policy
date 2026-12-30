'use strict';
const { execFile } = require('node:child_process');
const { isAbsolute } = require('node:path');

const failures = new Set([
  'explicit_deny', 'no_match', 'invalid_url', 'invalid_request', 'parser_mismatch',
  'dns_incomplete', 'address_forbidden', 'exception_expired', 'transport_unsupported',
  'policy_changed', 'connection_failed', 'peer_mismatch', 'tls_failed', 'config_invalid',
  'delivery_unknown'
]);

function validReply(result, exit) {
  if (result?.protocol_version !== 1 ||
      ![undefined, null, 'audit_failed'].includes(result.audit_error) ||
      (result.event != null && (typeof result.event !== 'object' || Array.isArray(result.event))) ||
      (result.alias_scope != null && typeof result.alias_scope !== 'string')) return false;
  const {status, error} = result;
  return (exit === 0 && error === null && Number.isInteger(status) && status >= 100 && status <= 599)
    || (exit === 1 && status === null && failures.has(error));
}

// Only administrators supply paths. Payload data travels through stdin.
exports.postJson = async function postJson({ binary, profile, policy }, value) {
  if (![binary, profile, policy].every(p => typeof p === 'string' && isAbsolute(p) && !p.includes('\0'))) throw new Error('invalid_paths');
  let body;
  try { body = JSON.stringify(value); } catch { throw new Error('invalid_body'); }
  if (!body || Buffer.byteLength(body) > 1048576) throw new Error('invalid_body');
  return new Promise((resolve, reject) => {
    const child = execFile(binary, ['post-json', profile, policy], {
      timeout: 15000, killSignal: 'SIGKILL', maxBuffer: 1048576
    }, (err, stdout) => {
      if (['ENOENT', 'EACCES', 'ENOTDIR'].includes(err?.code)) {
        reject(new Error('adapter_unavailable'));
        return;
      }
      if (!err || (err.code === 1 && !err.killed)) {
        try {
          const result = JSON.parse(stdout);
          if (validReply(result, err ? 1 : 0)) {
            resolve(result);
            return;
          }
        } catch { /* No native output in errors. */ }
      }
      reject(new Error('delivery_unknown'));
    });
    // Early policy/config rejection can close stdin before all bytes are read.
    child.stdin.on('error', () => {});
    child.stdin.end(body);
  });
};
