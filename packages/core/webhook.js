'use strict';
const { execFile } = require('node:child_process');
const { isAbsolute } = require('node:path');

// Only administrators supply paths. Payload data travels through stdin.
exports.postJson = async function postJson({ binary, profile, policy }, value) {
  if (![binary, profile, policy].every(isAbsolute)) throw new Error('invalid_paths');
  let body;
  try { body = JSON.stringify(value); } catch { throw new Error('invalid_body'); }
  if (!body || Buffer.byteLength(body) > 1048576) throw new Error('invalid_body');
  return new Promise((resolve, reject) => {
    const child = execFile(binary, ['post-json', profile, policy], {
      timeout: 15000, maxBuffer: 1048576
    }, (err, stdout) => {
      if (!err || err.code === 1) {
        try {
          const result = JSON.parse(stdout);
          if (typeof result.error === 'string' || Number.isInteger(result.status)) {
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
