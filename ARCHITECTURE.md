# 設計と配布の決定事項

## 判定を共有する範囲

Rust の純粋な判定コアを一つに保つ。同じ設定と観測値なら、呼び出す言語や環境にかかわらず同じ理由とルール ID を返す。ネットワークや時計を含む外部状態の取得は呼び出し側が担う。

| 境界 | 責務 |
| --- | --- |
| [outbound-policy-core](crates/core/src/lib.rs) | JSON 設定の検証、URL の正規化、ルール照合と理由コードの生成 |
| [接続ガード](docs/development/connection-guard.md) | 全候補の分類、内部例外、接続先の選択、peer と送信直前の設定・期限の照合 |
| [outbound-policy-https](crates/https/src/lib.rs) | 生 URL の取得、DNS、全候補の検査、接続先固定、TLS、送信制御、結果の記録。条件は [D1〜D5](THREAT_MODEL.md#6-設計判断と再検討条件) に従う |
| [outbound-policy-inventory](crates/inventory/src/lib.rs) | ローカルの記録を集計し、期間差分と未承認の候補を作る。診断コールバックと保存済み JSONL を同じ処理に渡す |
| CLI | ファイルの入出力と終了コードを担当 |
| npm | Wasm と JavaScript の API でコアを呼ぶ。Rust と共通の入力例で JSON の結果を照合。[Node.js・PHP の専用アダプター](docs/development/bindings.md) は別プロセスで Rust の HTTPS クライアントを使用 |
| IntelliJ Platform | [Kotlin/JVM から別プロセスの CLI を起動](docs/development/intellij.md)。同梱サンプルで通常判定を照合し、実行・照合失敗は UNKNOWN。Kotlin の JSON・Java PSI アダプターが位置を保持し、通常判定と集計は Rust に委譲。レポート閲覧は明示操作のみ |

## JSON と API の境界

[設定例](examples/billing.json) と [契約テスト](crates/core/tests/contracts.rs) を参照。設定の schema_version は 1、診断イベントは 2、集計結果は 3。v1 の読込条件は[移行手順](docs/inventory.md#旧形式の記録)を参照。policy_version は管理者が付ける適用版で、パッケージ版と独立している。

1. `Policy::parse_schema(&str) -> Result<Policy, ConfigError>` は必須項目、未知の項目、版、ID 重複などを検査する。ID と適用版は ASCII 英数字と `._-` の 1〜64 文字。ルール ID は並び順に依存させず、別用途に再利用しない。任意の path と ips（IP または CIDR の文字列配列）は省略可能。null と空の ips は拒否する。
2. `Policy::compile(self)` は構造検証後に Origin・メソッド・パス・IP の意味検証を行い、成功した CompiledPolicy にだけ `evaluate(&RequestObservation) -> Decision` を提供する。未解決と取得失敗を区別し、候補ゼロを許可にしない。判定理由は snake_case、同じ効果の ID は昇順。通常の allow だけでは送信できない。
3. [報告型](crates/core/src/report.rs) は通常判定、ガード、制御、送信結果を分ける。ガードの未実施は not_run。時刻は UTC の Unix 秒。生入力と設定には Debug や Serialize を実装せず、設定エラーはコードと必要な場合のみ 0 始まりのルール位置を返す。
4. [Diagnostics::execute](crates/guard/src/diagnostics.rs) が通常判定とガードの結果を保持し、許可された接続計画だけをアダプターに渡す。登録済みのラベルと承認した公開 Origin だけを平文で報告する。生 URL、パス、ヘッダー、本文、例外文字列をコールバックに渡さない。別名の対応表はメモリ内に分離し、外部テレメトリは行わない。

## 診断の境界

- `Guard::plan` は低レベルの接続計画 API で、診断を生成しない。診断を使うアダプターは `Diagnostics::execute` または `execute_async` を入口とし、[接続契約](docs/development/connection-guard.md) に従って transport 内で peer、TLS と送信直前の条件を検証する。要求の時刻は記録用で、例外審査には独立して渡された時計を使う。
- transport が HTTP 応答を受け取った場合はステータスコードにかかわらず送信済みとする。送達が不明なときは必ず `DeliveryUnknown` を返す。ほかのエラーは HTTP 送信前の失敗として扱う。
- 診断を有効にした要求ごとに同期コールバックを一度呼ぶ。ローカル保存の障害はコールバックの Err で伝える。下位エラーの内容は破棄し、通信結果を変更せずに audit_failed を返す。panic は回復対象に含めない。
- 開発版の報告形式に notification、internal_exception、任意の call_site を追加し、未登録の client を null にした。既存の公開済みスキーマはない。

## 棚卸しと別名の管理

- [集計](docs/inventory.md) はファイルを変更しない。アプリが JSONL を保存し、時刻・収集条件・欠損件数を期間ごとに管理する。診断は判定の記録であり、完全な入力や再認可の根拠として扱わない。
- 既定の連番別名に加え、明示指定された鍵で正規化 Origin を BLAKE3 の keyed_hash に渡し、先頭 128 ビットを別名に使える。比較用の識別子は同じ鍵と固定の用途文字列から別に算出する。別名から元のホストを復元する機能は持たない。対応表の保存は不要。鍵が異なる期間の別名を関連付けない。
- ガードに blake3 1.8.9（CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception）を追加した。実装の転用はない。依存版は Cargo.lock に固定する。

## ライセンスと公開

[MIT](LICENSE) を採用する。コアの直接依存は JSON 契約のための serde と serde_json、URL・IDNA 処理の url 2.5.9、ネットワーク照合の ipnet 2.12.3。追加した両 crate のライセンス表記は MIT OR Apache-2.0。ソースの転用はない。採用版は Cargo.lock に固定し、配布前に間接依存を含むライセンスと同梱表示を確認する。

初回公開までは API の破壊的変更を許容し、仕様・設定例・共通テストを同時に更新する。既存データの意味を変える変更はスキーマ版を上げて移行方法を記録する。理由コードの意味を別用途に転用しない。

[リリース手順](docs/development/release.md) に従い、全 crate、npm、IDE の版をそろえる。CLI は Rust コアをリンクし、npm は同じ版のコアを含む Wasm を同梱して読み込み時に版を照合する。IDE は同一版の CLI を別途配置する。初回公開は候補検証後にチャネルごとに判断し、当面は npm の private と Rust の publish = false を維持する。

## エラーの境界

`Decision.reason` は通常判定用の 8 種類に限定して JSON を読み込む。定義外の文字列や通信・記録専用の理由は拒否する。Rust の `Decision.reason` と `Execution.result` は引き続き `ReasonCode` を共有するため、手動で構築する場合はこの制約を守る。拡張可能な `ReasonCode` では未知の値を許可扱いしない。

`Execution.audit` の失敗型は `report::AuditError` に限定する。既存の JSON 表記 `audit_failed` を維持する。通信結果は記録失敗で上書きしない。コールバックは並行して呼ばれ得るため、保存先の同期は利用側が行う。
