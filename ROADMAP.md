# 開発順と完了条件

[親 Issue #1](https://github.com/AkitoTsukahara/outbound-policy/issues/1) の段階に対応する。進捗はこのリポジトリにある成果物を基準とする。

| 段階 | Issue | 成果物と次へ進む条件 |
| --- | --- | --- |
| 調査・設計 | #2・#3 | [比較](docs/research/oss-comparison.md)、[仕様](SPEC.md)、[脅威モデル](THREAT_MODEL.md)、[試験表](docs/research/verification.md) を収録。隔離試験の結果は #6 を参照 |
| 基盤 | #4 | Cargo workspace、設定・判定・報告の型、開発手順、CI。コア単体をテストできること |
| 通常評価 | #5 | 入力検証・正規化とルール照合を実装。[テスト](crates/core/tests/evaluate.rs) で U01〜U05 のコア部分と P01〜P04 を通信なしで再現 |
| 接続ガード | #6 | [接続契約](docs/development/connection-guard.md) と試験用 HTTPS アダプターで全候補・例外・追従停止を検証。製品用の実証は #9 |
| 段階導入 | #7 | [3 モードと診断](crates/guard/src/diagnostics.rs) を実装。隔離 HTTPS 試験で送信件数と通知を照合 |
| 運用 | #8 | [通信先の集計と比較](docs/inventory.md) を実装。固定 JSONL で未承認の下書き、期間差分、比較不能条件を確認 |
| 実行時 | #9 | [HTTPS クライアント](crates/https/src/lib.rs) を実装。Tokio・rustls・Hyper を用い、公開 API から隔離 DNS・TLS サーバーで検証 |
| 利用経路 | #10 | CLI と npm 向け Wasm/JS ライブラリの判定互換性を確認。Node.js・PHP は固定宛先への JSON POST に対応 |
| IDE 基盤 | #11 | [IntelliJ IDEA で CLI を呼び出す](docs/development/intellij.md)。共有例で判定の一致と失敗時の UNKNOWN を確認 |
| IDE 機能 | #13 | [設定補完・検証、Java HTTP の候補検査、診断の閲覧](docs/intellij.md) を実装。新規・継続違反と未承認候補を確認 |
| リリース | #12 | [リリース候補の記録](docs/research/release-candidate.md) と [チャネル別の公開手順](docs/development/release.md) を整備。実際の公開は別途判断 |

MVP は #9 まで。#6 で実証できなかった経路を #9 で有効にしない。Rust コアの crates.io 初回公開（[#53](https://github.com/AkitoTsukahara/outbound-policy/issues/53)）と npm 公開（#29）を並行して準備する。IDE プラグインの実機検証（#48）は別に進める。各チャネルの公開には個別の承認を得る。
