# 設計と配布の決定事項

## 判定を共有する範囲

Rust の純粋な判定コアを一つに保つ。同じ設定と観測値なら、呼び出す言語や環境にかかわらず同じ理由とルール ID を返す。ネットワークや時計を含む外部状態の取得は呼び出し側が担う。

| 境界 | 責務 |
| --- | --- |
| [outbound-policy-core](crates/core/src/lib.rs) | JSON 設定の検証、URL の正規化、ルール照合と理由コードの生成 |
| [接続ガード](docs/development/connection-guard.md) | 全候補の分類、内部例外、接続先の選択、peer と送信直前の設定・期限の照合 |
| 実行時アダプター | 生 URL の取得、DNS、全候補の検査、接続先固定、TLS、送信制御、結果の記録。条件は [D1〜D5](THREAT_MODEL.md#6-設計判断と再検討条件) に従う |
| 集計・CLI | ローカルの記録を読み、期間差分と未承認の候補を作る。保存と終了コードを担当 |
| npm | Wasm と JavaScript の API でコアを呼ぶ。Rust と共通の入力例で JSON の結果を照合。実通信への介入は別のランタイム連携で検証 |
| IntelliJ Platform | Kotlin/JVM で設定編集、静的解析、診断閲覧を提供。JNI、Wasm、別プロセスの比較は #11。動的 URL や読み込み失敗は UNKNOWN として扱う |

## JSON v1 と API の境界

[設定例](examples/billing.json) と [契約テスト](crates/core/tests/contracts.rs) を参照。設定と報告の schema_version は各 1 から始める。policy_version は管理者が付ける適用版で、パッケージ版と独立している。

1. `Policy::parse_schema(&str) -> Result<Policy, ConfigError>` は必須項目、未知の項目、版、ID 重複などを検査する。ID と適用版は ASCII 英数字と `._-` の 1〜64 文字。ルール ID は並び順に依存させず、別用途に再利用しない。任意の path と ips（IP または CIDR の文字列配列）は省略可能。null と空の ips は拒否する。
2. `Policy::compile(self)` は構造検証後に Origin・メソッド・パス・IP の意味検証を行い、成功した CompiledPolicy にだけ `evaluate(&RequestObservation) -> Decision` を提供する。未解決と取得失敗を区別し、候補ゼロを許可にしない。判定理由は snake_case、同じ効果の ID は昇順。通常の allow だけでは送信できない。
3. [報告型](crates/core/src/report.rs) は通常判定、ガード、制御、送信結果を分ける。ガードの未実施は not_run。時刻は UTC の Unix 秒。生入力と設定には Debug や Serialize を実装せず、設定エラーはコードと必要な場合のみ 0 始まりのルール位置を返す。
4. 報告型は文字列の機密性を検証しない。#7 で出力前に登録済み ID とメソッドを確認し、既知の公開 Origin 以外はローカル別名または unknown にする。生 URL、パス、ヘッダー、本文、例外を渡さない。対応表は出力から分離し、外部テレメトリは既定で無効とする。

## ライセンスと公開

[MIT](LICENSE) を採用する。コアの直接依存は JSON 契約のための serde と serde_json、URL・IDNA 処理の url 2.5.9、ネットワーク照合の ipnet 2.12.3。追加した両 crate のライセンス表記は MIT OR Apache-2.0。ソースの転用はない。採用版は Cargo.lock に固定し、配布前に間接依存を含むライセンスと同梱表示を確認する。

初回公開までは API の破壊的変更を許容し、仕様・設定例・共通テストを同時に更新する。既存データの意味を変える変更はスキーマ版を上げて移行方法を記録する。理由コードの意味を別用途に転用しない。

npm ライブラリと IDE プラグインを個別に配布する方針。npm は #10 でパッケージのインストールと Wasm 読み込みを検証し、#12 で公開手順を整備する。IDE は #11・#13 で対応環境と同梱方式を検証する。npm の名称、プラグインの配布先、crates.io 公開は未決定。Rust crate は当面 publish = false とする。
