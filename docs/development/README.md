# 開発ガイド

## 提供方針

- **npm ライブラリ**として Rust の判定コアを Wasm/JavaScript 経由で提供します。[Node.js・PHP の連携と試験手順](bindings.md) を参照してください。
- **JetBrains IntelliJ Platform プラグイン**を Kotlin/JVM で開発します。[IntelliJ IDEA と Rust CLI の連携・ビルド手順](intellij.md) を参照してください。[利用例](../intellij.md) に設定編集、Java の静的解析、レポート閲覧の手順があります。
- Rust の実行時アダプターは [Hyper の HTTP/1.1 接続 API](connection-guard.md) を使用します。通信制御の対象は検証済みアダプターを通過する要求に限ります。

## 開発

Rust stable と rustfmt、Clippy を使用します。初回は依存パッケージの取得が必要です。

```sh
cargo build -p outbound-policy-core --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

[接続ガードの隔離試験](connection-guard.md) は Linux で `scripts/test-isolated.sh` を実行する。jq、iproute2、sudo、unshare が必要。新しいネットワーク名前空間内のループバックだけにアドレスを付与し、テストバイナリは一般ユーザーで実行する。通常の cargo test ではこの試験をスキップし、CI で別途実行する。

## 配布前の検証

[候補の作成と公開手順](release.md) · [検証記録と性能の測定条件](../research/release-candidate.md) · [セキュリティ報告](../../SECURITY.md)

## 設計資料

- [製品仕様とモード別の動作](../../SPEC.md) · [脅威モデルと接続条件](../../THREAT_MODEL.md)
- [コア API・配布の決定事項](../../ARCHITECTURE.md) · [ロードマップ](../../ROADMAP.md)
- [競合 OSS 比較](../research/oss-comparison.md) · [実測結果と受け入れ試験](../research/verification.md)

[MIT License](../../LICENSE)。npm と Rust コアの crates.io は 0.1.0 を公開済みです（[#53](https://github.com/AkitoTsukahara/outbound-policy/issues/53)・[現在の導入ガイド](../../README.md)）。他経路の配布状況と次回公開の手順は [npm](npm.md)・[リリース手順](release.md) を参照してください。

## 依存関係の更新

[Dependabot](../../.github/dependabot.yml) は Cargo ワークスペース、packages/core の npm 依存、integrations/intellij の Gradle 依存と GitHub Actions を毎週月曜 09:00（日本時間）に確認する。通常のマイナー・パッチ更新をエコシステムごとにまとめ、メジャー更新は個別に確認する。脆弱性アラートとセキュリティ更新は GitHub のリポジトリ設定で別途有効にする。

更新 PR は自動マージしない。変更履歴、Cargo.lock、依存ライセンス、CI の結果を確認する。URL 解析や TLS に影響する変更では、入力例と隔離試験の結果を確認する。Gradle 更新時は Wrapper のチェックサムと対象 IDE でのテストを確認する。

## CI の依存関係

GitHub Actions では GitHub 提供の [checkout v7](https://github.com/actions/checkout/blob/v7/LICENSE)、[setup-node v7](https://github.com/actions/setup-node/blob/v7/LICENSE)、[setup-java v6](https://github.com/actions/setup-java/blob/v6/LICENSE) を使う。いずれも MIT ライセンスで、配布物には同梱しない。Gradle Wrapper と Kotlin の版と帰属は [IntelliJ 開発手順](intellij.md) に記載する。

## GitHub Pages

[サイト](https://akitotsukahara.github.io/outbound-policy/) は `site/` を元に生成する。Rust stable、Python 3.9 以上、Node.js 22 以上で、ルートから次を実行し http://127.0.0.1:8000/ を開く。

```sh
python3 scripts/build-pages.py
python3 -m http.server --bind 127.0.0.1 --directory target/pages 8000
```

専用ドキュメントは [本文の編集手順](../user-guide/README.md) に従い日英を更新して `node scripts/render-user-docs.cjs` で再生成する。Pages ビルドは `--check` で生成結果を確認し、`site/docs/` の静的ページをコピーする。

生成時に CLI で24通りを評価し、請求通知の期待値と照合する。デモは同梱した結果を選択肢に応じて表示し、ブラウザーから試験用の送信先へ接続しない。設定例や選択肢を変える場合は HTML と生成スクリプトも合わせて確認する。

[公開ワークフロー](../../.github/workflows/pages.yml) は PR で生成を試験し、main からだけ公開する。GitHub 提供の [upload-pages-artifact v5](https://github.com/actions/upload-pages-artifact/blob/v5/LICENSE) と [deploy-pages v5](https://github.com/actions/deploy-pages/blob/v5/LICENSE) は MIT ライセンスで、サイトには同梱しない。
