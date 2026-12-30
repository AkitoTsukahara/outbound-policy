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

## Rust で試す

Rust stable を用意し、このリポジトリのルートで次のコマンドを実行してください。[サンプル](crates/core/examples/billing.rs) は上の設定で 2 件のリクエストを評価します。評価時に DNS 問い合わせや HTTP 送信は行いません。

```sh
cargo run --locked -p outbound-policy-core --example billing
```

```text
POST  Allow  ExplicitAllow
GET  Deny  NoMatch
```

## 判定結果の読み方

`Policy::parse_schema(json)?.compile()?` で設定を検証し、`evaluate` にリクエストを渡します。明示的な拒否を優先し、一致するルールがなければ拒否します。IP 条件の判定に名前解決が必要な場合は `Pending`、入力が不正な場合は `Invalid` を返します。どちらも許可として扱わないでください。

Rust では通常ルールの評価に加えて、名前解決の結果を渡して接続候補を検査できます。**このライブラリ単体では HTTP 通信を遮断しません。** 上の例の `report_only` は違反を検出するためのモードで、実行時に違反を遮断するには対応アダプターと `enforce` が必要です。実行時アダプター、npm パッケージ、IntelliJ プラグインは未公開です。

## 通信を観測してから制限する

設定の `mode` で、通常ルールに違反したリクエストの扱いを選べます。どのモードでも対応アダプターが処理したリクエストの判定をローカルで受け取れます。

| モード | 通常ルールに違反し、接続ガードを通過できる場合 |
| --- | --- |
| `discovery` | 送信し、観測結果を記録する |
| `report_only` | 送信し、違反を通知する |
| `enforce` | 送信を止め、違反を通知する |

未承認の内部宛先や不完全な名前解決は全モードで遮断します。[診断サンプル](crates/guard/examples/diagnostics.rs) では、先ほどの請求通知の宛先に架空の内部 IP を指定します。ネットワーク接続は行いません。

```sh
cargo run --locked -p outbound-policy-guard --example diagnostics
```

出力の `policy_decision.verdict` は `allow` ですが、`guard_decision.block` は `address_forbidden`、送信結果は `not_sent` になります。

診断は `Diagnostics::execute` に渡したコールバックで受け取れます。既定では宛先をローカルの別名で表示し、パス、クエリ、ヘッダー、本文は含めません。記録に失敗した場合は `Execution::audit` と `Diagnostics::dropped()` で確認できます。

## 送信先を棚卸しする

`outbound-policy-inventory` は、診断イベントをクライアントと送信先ごとにまとめます。初回・最終観測時刻、メソッド、送信・遮断・送達不明の件数を確認できます。[2 期間のサンプル](crates/inventory/examples/inventory.rs) をテキストと JSON で表示できます。

```sh
cargo run --locked --example inventory
cargo run --locked --example inventory -- --json
```

サンプルでは `new.example` が新規、`old.example` が今回未観測です。`notify.example` への POST は両期間にあり、判定が許可からルール不一致に変わっています。未観測だけを理由に既存ルールを削除しないでください。

Discovery で実際に送信された公開先のうち、ルールに一致しなかった通信をレビュー用の下書きにまとめます。**下書きはそのまま設定に読み込めません。** 用途とパスの範囲を確認してから、必要なルールを作成してください。

保存済みの診断を扱うには、[集計と期間比較の手順](docs/inventory.md) を参照してください。

## 接続先の検査

`outbound-policy-guard` は、HTTPS の接続候補に禁止アドレスが含まれている場合や、名前解決が不完全な場合に、接続計画の作成を拒否します。内部通信には通常の許可ルールと期限付きの組織例外が必要です。

DNS、接続先の固定、証明書検証、リダイレクトの制御は [HTTP クライアントとの連携](docs/development/connection-guard.md) が必要です。既存の HTTP クライアントに追加するだけで SSRF を防げるものではありません。

[ポリシーの仕様](SPEC.md) · [保護範囲と制限](THREAT_MODEL.md) · [MIT License](LICENSE)
