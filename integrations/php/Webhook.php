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
    ) {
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
        $process = @proc_open(
            [$this->binary, 'post-json', $this->profile, $this->policy],
            [['pipe', 'r'], ['pipe', 'w'], ['file', '/dev/null', 'w']],
            $pipes
        );
        if (!is_resource($process)) {
            throw new \RuntimeException('adapter_unavailable');
        }
        $offset = 0;
        while ($offset < strlen($json)) {
            $n = @fwrite($pipes[0], substr($json, $offset));
            if (!$n) {
                break;
            }
            $offset += $n;
        }
        fclose($pipes[0]);
        $output = stream_get_contents($pipes[1]);
        fclose($pipes[1]);
        $exit = proc_close($process);
        $result = json_decode($output ?: '', true);
        if (!in_array($exit, [0, 1], true) || !is_array($result)
            || (!is_string($result['error'] ?? null) && !is_int($result['status'] ?? null))) {
            throw new \RuntimeException('delivery_unknown');
        }
        return $result;
    }
}
