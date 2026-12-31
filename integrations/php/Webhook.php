<?php
declare(strict_types=1);

namespace OutboundPolicy;

/** Unix only. Inject trusted absolute paths from application configuration. */
final class Webhook
{
    public function __construct(
        private string $binary,
        private string $profile,
        private string $policy,
        private int $timeoutMs = 15000,
    ) {
        if ($timeoutMs < 1 || $timeoutMs > 15000) {
            throw new \InvalidArgumentException('invalid_timeout');
        }
        foreach ([$binary, $profile, $policy] as $path) {
            if (!str_starts_with($path, '/') || str_contains($path, "\0")) {
                throw new \InvalidArgumentException('invalid_paths');
            }
        }
    }

    public function postJson(mixed $value): array
    {
        $json = json_encode($value, JSON_THROW_ON_ERROR);
        if (strlen($json) > 1048576) {
            throw new \InvalidArgumentException('invalid_body');
        }
        if (!is_file($this->binary) || !is_executable($this->binary)) {
            throw new \RuntimeException('adapter_unavailable');
        }
        $deadline = hrtime(true) + $this->timeoutMs * 1000000;
        $process = @proc_open(
            [$this->binary, 'post-json', $this->profile, $this->policy],
            [['pipe', 'r'], ['pipe', 'w'], ['file', '/dev/null', 'w']],
            $pipes
        );
        if (!is_resource($process)) {
            throw new \RuntimeException('adapter_unavailable');
        }
        try {
            [$output, $exit] = self::exchange($process, $pipes, $json, $deadline);
        } finally {
            foreach ($pipes as $pipe) {
                if (is_resource($pipe)) {
                    fclose($pipe);
                }
            }
            if (!isset($exit)) {
                @proc_terminate($process, 9);
            }
            proc_close($process);
        }
        $reply = json_decode($output);
        if (!self::validReply($reply, $exit)) {
            throw new \RuntimeException('delivery_unknown');
        }
        return json_decode($output, true);
    }

    private static function validReply(mixed $r, int $exit): bool
    {
        if (!is_object($r) || ($r->protocol_version ?? null) !== 1 ||
            !property_exists($r, 'error') || !property_exists($r, 'status') ||
            !in_array($r->audit_error ?? null, [null, 'audit_failed'], true) ||
            (isset($r->event) && !is_object($r->event)) ||
            (isset($r->alias_scope) && !is_string($r->alias_scope))) {
            return false;
        }
        if ($exit === 0) {
            return $r->error === null && is_int($r->status) && $r->status >= 100 && $r->status <= 599;
        }
        return $exit === 1 && $r->status === null && in_array($r->error, [
            'explicit_deny', 'no_match', 'invalid_url', 'invalid_request', 'parser_mismatch',
            'dns_incomplete', 'address_forbidden', 'exception_expired', 'transport_unsupported',
            'policy_changed', 'connection_failed', 'peer_mismatch', 'tls_failed', 'config_invalid',
            'delivery_unknown',
        ], true);
    }

    // Drain stdout while feeding stdin. Save the first observed exit code because
    // PHP before 8.3 can lose it on subsequent status checks or proc_close.
    private static function exchange($process, array $pipes, string $body, int $deadline): array
    {
        if (!stream_set_blocking($pipes[0], false) || !stream_set_blocking($pipes[1], false)) {
            throw new \RuntimeException('delivery_unknown');
        }
        $offset = 0;
        $output = '';
        $exit = null;
        while (($remaining = $deadline - hrtime(true)) > 0) {
            if ($exit === null) {
                $state = proc_get_status($process);
                if (!$state['running']) {
                    $exit = $state['exitcode'];
                }
            }
            $read = feof($pipes[1]) ? [] : [$pipes[1]];
            $write = is_resource($pipes[0]) && $exit === null ? [$pipes[0]] : [];
            if (!$read && !$write) {
                if ($exit !== null) {
                    return [$output, $exit];
                }
                usleep(1000);
                continue;
            }
            $except = null;
            if (@stream_select($read, $write, $except, 0, min(50000, intdiv($remaining, 1000))) === false) {
                break;
            }
            if ($read) {
                $chunk = @fread($pipes[1], 8192);
                if ($chunk === false || strlen($output) + strlen($chunk) > 1048576) {
                    break;
                }
                $output .= $chunk;
            }
            if ($write) {
                $n = @fwrite($pipes[0], substr($body, $offset, 8192));
                $offset += (int)$n;
                // A configuration rejection can close stdin before consuming the body.
                if ($n === false || $offset === strlen($body)) {
                    fclose($pipes[0]);
                }
            }
        }
        throw new \RuntimeException('delivery_unknown');
    }
}
