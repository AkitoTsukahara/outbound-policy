# outbound-policy

[English](README.en.md)

サーバーアプリから外部 API や Webhook への送信先を、HTTP クライアントごとに定義するライブラリです。送信先のホストだけでなく、ポート、HTTP メソッド、パス、IP アドレスも条件にできます。

現在はソースから導入できる **0.1.0 のリリース候補**です。npm、crates.io、JetBrains Marketplace では未公開です。オフライン判定だけで実際の通信を遮断することはできません。

[CLI](docs/cli.md) · [Node.js と PHP](docs/integrations.md) · [IntelliJ IDEA](docs/intellij.md) · [性能と検証範囲](docs/research/release-candidate.md) · [脆弱性の非公開報告](SECURITY.md)

## 請求通知の送信先を限定する

専用 HTTPS クライアントで次の設定を使うと、`billing` から請求通知 API への POST だけが通常ルールを通過します。ほかのメソッドは送信前に遮断します。

```json
{
  "schema_version": 1,
  "policy_version": "billing-08",
  "mode": "enforce",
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

この[設定例](examples/billing-enforce.json)では、同じホストでも `GET /v1/invoices` や `POST /v1/invoices/` は一致しません。パスを省略すると、すべてのパスが対象になります。

## CLI や Node.js で試す

Rust stable を用意し、リポジトリのルートで次のコマンドを実行すると、設定例を検証できます。

```sh
cargo run --locked -p outbound-policy-cli -- --json validate examples/billing-enforce.json
```

[CLI ガイド](docs/cli.md) では、送信せずに判定を試す方法や、保存したイベントから差分とルール候補を確認する方法を紹介します。

[Node.js と PHP の利用ガイド](docs/integrations.md) には、Node.js での Wasm 判定と、両言語から専用の Rust クライアントで JSON Webhook を送る例があります。既存の fetch や Guzzle の通信には影響しません。

## IntelliJ IDEA で設定と送信先を確認する

[IntelliJ IDEA 2026.1 向けプラグイン](docs/intellij.md) は、設定ファイルの補完・検証と、Java の HTTP リクエスト候補の検査に対応しています。ローカルの Rust CLI を使い、送信せずに判定理由と一致したルールを確認できます。静的に判定できない呼び出しは `UNKNOWN` と表示します。

Tools メニューから保存済みの診断を開くと、送信先の一覧、新規・継続違反と未承認のルール候補を確認できます。プラグインはアプリの通信を制御せず、設定を自動変更しません。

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

上の例は `enforce` で遮断します。違反を観測する場合は [report_only の設定例](examples/billing.json) を使えます。**観測用の設定では接続ガードを通過した違反リクエストも送信されます。**

## Rust アプリで HTTPS 送信を制御する

[実行例](crates/https/examples/preflight.rs) は請求通知の POST だけを許可し、同じ宛先への GET を試します。DNS の前で拒否するため、送信先のサーバーを用意する必要はありません。直結が認められた環境で実行してください。

```sh
cargo run --locked -p outbound-policy-https --example preflight
```

結果は `no_match`、`guard_decision` は `not_run`、`outcome` は `not_sent` です。アプリから使う場合は、[Client::new](crates/https/src/lib.rs) にクライアント ID、コンパイル済みのポリシー、組織の保護対象と例外、接続設定を渡します。以下は初期化後に JSON を送る例です。

```rust
use outbound_policy_https::{Bytes, HeaderValue, Method, Request};

let mut request = Request::new(Method::Post, "https://notify.example/v1/invoices");
request.content_type = Some(HeaderValue::from_static("application/json"));
request.body = Bytes::from_static(br#"{"invoice":42}"#);
let execution = client.send(request, &diagnostics, |event| {
    serde_json::to_writer(std::io::stdout().lock(), event)
}).await;
```

通信結果は `execution.result`、記録結果は `execution.audit` で確認します。3xx を含む HTTP 応答は呼び出し側でステータスを確認してください。記録の失敗や送達不明を理由に同じ請求通知を自動再送しないでください。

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

複数の送信で同じ `&Diagnostics` を共有できます。診断は `Diagnostics::execute` に渡したコールバックで受け取れます。既定では宛先をローカルの別名で表示し、パス、クエリ、ヘッダー、本文は含めません。記録に失敗した場合は `Execution::audit` と `Diagnostics::dropped()` で確認できます。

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

### 対応範囲とコスト

- **制御対象は専用クライアントを通る通信だけです。** 既存の reqwest、独自 SDK、生ソケット、他プロセスの通信は対象外です。ネットワーク全体の SSRF 防御は保証しません。
- Tokio 上の HTTPS 直結・HTTP/1.1 に対応します。平文 HTTP、HTTP/2・3、proxy、接続共有、自動再試行、リダイレクトの自動追従には対応しません。HTTP_PROXY・HTTPS_PROXY・ALL_PROXY が設定されている場合は初期化を拒否します。OS や組織の経路要件も事前に確認してください。
- 管理者指定の信頼する再帰 DNS サーバーが必要です。名前ごとに TCP で A と AAAA を順番に問い合わせます。IP リテラルは DNS を省略します。問い合わせは暗号化されないため、信頼できる経路を使用してください。
- 毎回 DNS 解決、TCP 接続、TLS ハンドシェイクを行い、接続プールを使う場合より遅延と負荷が増えます。本文はメモリに保持し、応答本文は 8 MiB までです。送信後の上限超過や読み取り失敗は `delivery_unknown` として扱います。タイムアウトは 0 秒より長く 300 秒以下で指定します。
- 設定はクライアントの生成時に固定します。ポリシーの切替時は旧クライアントの利用と進行中の要求を管理してください。処理途中に Future を破棄すると、送達状況や診断記録が残らない場合があります。

[DNS と TLS の接続条件](docs/development/connection-guard.md) · [隔離環境での検証範囲](docs/research/verification.md)

[ポリシーの仕様](SPEC.md) · [保護範囲と制限](THREAT_MODEL.md) · [MIT License](LICENSE)
