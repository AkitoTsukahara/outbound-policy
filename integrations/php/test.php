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
