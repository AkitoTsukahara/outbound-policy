# outbound-policy

サーバーアプリから外部 API や Webhook への送信先を、HTTP クライアントごとに定義するライブラリです。送信先のホストだけでなく、ポート、HTTP メソッド、パス、IP アドレスも条件にできます。

## 請求通知の送信先を限定する

たとえば、請求処理を担当する `billing` クライアントから、通知用 API への POST だけを許可するには、次のように設定します。

```json
{
  "schema_version": 1,
  "policy_version": "billing-07",
  "mode": "report_only",
  "rules": [
    {
      "id": "invoice-notification",
      "effect": "allow",
      "client": "billing",
      "origin": "https://notify.example",
      "methods": ["POST"],
      "path": "/v1/invoices"
    }
  ]
}
```

この[設定例](examples/billing.json)では、同じホストでも `GET /v1/invoices` や `POST /v1/invoices/` は一致しません。パスを省略すると、すべてのパスが対象になります。

## 利用できる機能

開発版の Rust コアでは、JSON の構造を `Policy::parse_schema` で検証できます。ルールの評価と HTTP 通信の遮断にはまだ対応していません。npm パッケージと IntelliJ プラグインは未公開です。

[ポリシーの仕様](SPEC.md) · [保護範囲と制限](THREAT_MODEL.md) · [MIT License](LICENSE)
