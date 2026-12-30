# 開発ガイド

## 提供方針

- **npm ライブラリ**として Rust の判定コアを Wasm/JavaScript 経由で提供します。Node.js の実通信を捕捉するアダプターは別途検証します。
- **JetBrains IntelliJ Platform プラグイン**を Kotlin/JVM で開発します。まず IntelliJ IDEA で設定の補完・検証、通信先の静的解析、記録済みレポートの閲覧と差分確認に対応します。
- Rust の実行時アダプターは reqwest を第一候補とします。通信制御の対象は検証済みアダプターを通過する要求に限ります。

## 開発

Rust stable と rustfmt、Clippy を使用します。初回は依存パッケージの取得が必要です。

```sh
cargo build -p outbound-policy-core --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

[接続ガードの隔離試験](connection-guard.md) は Linux で `scripts/test-isolated.sh` を実行する。jq、iproute2、sudo、unshare が必要。新しいネットワーク名前空間内のループバックだけにアドレスを付与し、テストバイナリは一般ユーザーで実行する。通常の cargo test ではこの試験をスキップし、CI で別途実行する。

## 設計資料

- [製品仕様とモード別の動作](../../SPEC.md) · [脅威モデルと接続条件](../../THREAT_MODEL.md)
- [コア API・配布の決定事項](../../ARCHITECTURE.md) · [ロードマップ](../../ROADMAP.md)
- [競合 OSS 比較](../research/oss-comparison.md) · [実測結果と受け入れ試験](../research/verification.md)

[MIT License](../../LICENSE)。npm への初回公開は互換性と配布手順の検証後に行います。crates.io への公開は未定です。
