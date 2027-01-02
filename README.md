# outbound-policy

[![CI](https://github.com/AkitoTsukahara/outbound-policy/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/AkitoTsukahara/outbound-policy/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-186452)](LICENSE)

サーバーアプリの HTTP クライアントごとに、送信できる宛先と操作を定義する Rust ライブラリです。たとえば、請求処理から通知 API への `POST` だけを許可し、同じ宛先への `GET` を拒否できます。

**[ドキュメント（導入・設定・機能別ガイド）](https://akitotsukahara.github.io/outbound-policy/docs/ja/)** · **[ブラウザーで試す](https://akitotsukahara.github.io/outbound-policy/#playground)** · [Rust](docs/rust.md) · [Node.js / PHP](docs/integrations.md) · [CLI](docs/cli.md) · [IntelliJ IDEA](docs/intellij.md) · [English](README.en.md)

## アプリに組み込む

新規プロジェクトなら最初に `cargo new --bin outbound-demo` で作成し、`cd outbound-demo` します。公開版のRust・Node.jsをそれぞれゼロから試す完全な手順は [クイックスタート](https://akitotsukahara.github.io/outbound-policy/docs/ja/quickstart/) にあります。

[0.1.0 のソースと Apple Silicon 向け検証キット](https://github.com/AkitoTsukahara/outbound-policy/releases/tag/v0.1.0) は GitHub Releases から取得できます。JetBrains Marketplace では未公開です。

| やりたいこと | 使うもの |
| --- | --- |
| 送信せずにルールを評価する | [Rust コア](crates/core/examples/billing.rs) · [Node.js 22+ / Wasm](docs/integrations.md) |
| 接続先の IP と TLS も検査して送る | [Rust HTTPS クライアント](docs/rust.md) |
| 固定宛先に JSON を送る | [Node.js / PHP Webhook](docs/integrations.md) と同じ版の送信バイナリ |
| 設定の検証や送信先の棚卸しをする | [CLI](docs/cli.md) · [期間比較](docs/inventory.md) |
| Java の送信候補をエディターで調べる | [IntelliJ IDEA 2026.3 プラグイン](docs/intellij.md) |

Node.js 22 以降では [npm パッケージ](https://www.npmjs.com/package/@akito_tsukahara/outbound-policy) をインストールします。Wasm を同梱しているため Rust は不要です。

```sh
npm install @akito_tsukahara/outbound-policy@0.1.0
```

Rust では [crates.io のコア](https://crates.io/crates/outbound-policy-core) をアプリの `Cargo.toml` に追加します。

```toml
[dependencies]
outbound-policy-core = "0.1.0"
```

```rust
use outbound_policy_core::{ConfigError, Policy, RequestObservation, Resolution};

fn main() -> Result<(), ConfigError> {
    let policy =
        Policy::parse_schema(include_str!("../billing-enforce.json"))?.compile()?;
    for method in ["POST", "GET"] {
        let result = policy.evaluate(&RequestObservation {
            client: "billing",
            method,
            raw_url: "https://notify.example/v1/invoices",
            resolution: Resolution::NotRun,
        });
        println!("{method}  {:?}  {:?}", result.verdict, result.reason);
    }
    Ok(())
}
```

上の例はアプリの `src/main.rs` に置き、[billing-enforce.json](examples/billing-enforce.json) をアプリのルートにコピーして `cargo run` で実行します。IP 条件で名前解決が必要な `Pending` と、不正な入力を示す `Invalid` は許可として扱わないでください。

## クイックスタート

ソースリポジトリのサンプルを試す場合の手順です。

Rust stable と Git があれば、ネットワークにリクエストを送らずに2件の判定を試せます。初回のソースと依存関係の取得にはインターネット接続が必要です。

```sh
git clone https://github.com/AkitoTsukahara/outbound-policy.git
cd outbound-policy
cargo run --locked -p outbound-policy-core --example billing
```

```text
POST  Allow  ExplicitAllow
GET  Deny  NoMatch
```

[サンプルコード](crates/core/examples/billing.rs) は次の [JSON](examples/billing-enforce.json) を読み込み、メソッドだけが異なるリクエストを評価します。`methods` を `["GET"]` に変えて再実行すると、結果が逆になります。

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

`origin` はスキーム、ホスト、ポートの組です。`path` は完全一致で、末尾の `/` も区別します。省略するとすべてのパスが対象です。明示的な拒否が優先され、一致する許可がなければ拒否されます。

## 実際に送信を止めるには

**通信を制御するのは専用クライアントを通るリクエストだけです。** オフライン判定や IDE の検査は、既存の `fetch`、Guzzle、reqwest の通信に影響しません。

専用 Rust クライアントは `enforce` で通常ルール違反を送信前に遮断します。`discovery` と `report_only` では接続ガードを通過した違反リクエストも送信されます。未承認の内部宛先や不完全な名前解決は全モードで遮断します。対応範囲は [HTTPS 直結・HTTP/1.1](docs/rust.md#対応範囲とコスト) です。

[仕様](SPEC.md) · [保護範囲と制限](THREAT_MODEL.md) · [不具合報告](https://github.com/AkitoTsukahara/outbound-policy/issues) · [セキュリティ報告](SECURITY.md) · [MIT ライセンス](LICENSE)

## プライバシー・セキュリティ・サポート

[プライバシー方針](PRIVACY.md) · [セキュリティ報告](SECURITY.md) · [サポート方針](SUPPORT.md) · [コントリビューション](CONTRIBUTING.md) · [行動規範](CODE_OF_CONDUCT.md)
