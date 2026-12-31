<?php
declare(strict_types=1);

use OutboundPolicy\Webhook;

require __DIR__ . '/Webhook.php';
$root = dirname(__DIR__, 2);
$profile = $root . '/fixtures/webhook.json';
$hook = new Webhook($argv[1], $profile, $root . '/fixtures/webhook-policy.json');
$result = $hook->postJson(['marker' => 'secret']);
if ($result['status'] !== null || $result['error'] !== 'address_forbidden'
    || $result['event']['outcome'] !== 'not_sent' || str_contains(json_encode($result), 'secret')) {
    throw new RuntimeException('guard_test_failed');
}
$report = new Webhook($argv[1], $profile, $root . '/examples/billing.json');
if ($report->postJson([])['error'] !== 'config_invalid') {
    throw new RuntimeException('mode_test_failed');
}

$mock = $root . '/fixtures/mock-webhook.py';
$cases = json_decode(file_get_contents($root . '/fixtures/webhook-replies.json'), true, 512, JSON_THROW_ON_ERROR);
foreach ($cases as $index => [, $expected, $valid]) {
    try {
        $actual = (new Webhook($mock, "/$index", $profile))->postJson([]);
    } catch (RuntimeException $e) {
        if ($valid || $e->getMessage() !== 'delivery_unknown') {
            throw $e;
        }
        continue;
    }
    if (!$valid || $actual !== $expected) {
        throw new RuntimeException("invalid_reply_case_$index");
    }
}
foreach (['partial', 'overflow', 'stall', 'hang', 'missing'] as $mode) {
    $timed = in_array($mode, ['stall', 'hang'], true);
    $start = hrtime(true);
    try {
        $binary = $mode === 'missing' ? "$root/fixtures/missing" : $mock;
        (new Webhook($binary, "/$mode", $profile, $timed ? 400 : 15000))
            ->postJson($mode === 'stall' ? str_repeat('x', 1000000) : []);
    } catch (RuntimeException $e) {
        if ($e->getMessage() !== ($mode === 'missing' ? 'adapter_unavailable' : 'delivery_unknown')
            || ($timed && hrtime(true) - $start > 3000000000)) {
            throw $e;
        }
        continue;
    }
    throw new RuntimeException("unexpected_success_$mode");
}
