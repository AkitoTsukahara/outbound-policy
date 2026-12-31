# IntelliJ 連携の選定と再現手順

[CSP Inspector #96](https://github.com/AkitoTsukahara/csp-inspector/issues/96) の責務分離を採用する。判定と理由は Rust コアが生成し、Kotlin/JVM はデータの準備、呼び出し、表示を担当する。#11 では互換性確認に限定し、PSI からの抽出やレポートの表示は #13 で扱う。

## 実行方式

| 候補 | ビルド・配布と OS / CPU | 応答性・キャンセル・障害 |
|---|---|---|
| JNI | Rust cdylib と JNI 境界が必要。OS・CPU ごとのビルド、署名、ロードと更新を管理 | 同一プロセスで起動コストを抑えられる見込み。中断は Rust 側の協調が必要で、ネイティブ障害は IDE に波及し得る |
| JVM 上の Wasm | 純 JVM 実装なら共通 Wasm を同梱できる。ネイティブランタイムなら機種別配布が必要。既存の Node 向け JS バインディングを置き換える ABI とランタイムの選定が必要 | 初期化と境界コピーが発生。時間・メモリ制限と trap の扱いを要検証。ホストの通信機能は与えない |
| CLI 子プロセス（採用） | 既存の Rust CLI を同一リビジョンで別ビルド。ZIP に JVM クラスと固定サンプルを収録。実行環境に合う CLI は利用者が指定 | 起動とファイル入出力が毎回発生。2 件を一括処理し、IDE のバックグラウンドタスクから中断可能。CLI の異常終了を隔離できる |

初期対象は IntelliJ IDEA 2026.1（261.*）、macOS と Linux の x86_64。Windows、arm64、他の IDE は未検証。[配布と署名の手順](marketplace.md)に従う。CLI の自動更新と同梱は行わない。個別インストールでは版の不一致が起こり得る。固定例の一致だけでは全 API の互換性やバイナリの真正性は証明できない。

## 登録と境界

- プラグイン ID は `dev.outboundpolicy.idea`、アクション ID は `OutboundPolicy.CheckEvaluator`。ToolsMenu に登録する。必須は com.intellij.modules.platform のみ。JSON と Java は任意依存で、各プラグインのロード時に別の XML から拡張を登録する。
- 管理された絶対パスだけを ProcessBuilder に渡す。シェルを介さず、PATH や開いているプロジェクトから実行ファイルを探さない。プロジェクトの Gradle スクリプトを実行するのは開発者が信頼済みのソースをビルドする場合に限る。
- 互換性確認も検査と同じ `--json ide` を使う。固定の 2 件とポリシーはメモリから標準入力に渡し、判定配列全体を比較する。正常な応答でも CLI の version と core の両方がビルド時に埋め込んだ版と一致しなければ UNKNOWN とする。旧形式の応答も拒否する。
- 約 20 ms 間隔で中断を確認する。自己診断はキャンセル、プロジェクト破棄、起動後 5 秒の期限超過で子プロセスを停止する。エラー時にパス、標準出力、標準エラーを UI に表示しない。

## ビルドと試験

```sh
cargo build --locked -p outbound-policy-cli
cli="$PWD/target/debug/outbound-policy"
cd integrations/intellij
./gradlew -PpolicyCli="$cli" test buildPlugin
```

手元の SDK を使う場合は `-PlocalIdea=/absolute/path/to/IDE`（macOS はアプリ内 Contents）を追加する。依存が取得済みなら `--offline` を使える。[手動確認](../intellij.md) と [試験表](../research/verification.md) も参照。

2026-12-30 に macOS x86_64、IDEA 261.22158.277 のテスト環境で、Rust debug CLI の起動から固定 2 件の照合・後片付けまでを 10 回測定した。初回 437 ms、続く 9 回は 11.9〜18.3 ms（中央値 12.7 ms）。単一環境での参考値で、JNI と Wasm は未測定。入力ごとのプロセス起動は避ける。#13 ではファイルごとに一括評価する。大規模プロジェクトでの頻度や負荷は #12 で測定する。

## ビルド依存と帰属

Gradle 9.0.0 Wrapper は Gradle, Inc. の生成物を [Apache-2.0](../../integrations/intellij/gradle/wrapper/LICENSE) と [NOTICE](../../integrations/intellij/gradle/wrapper/NOTICE) 付きで管理する。JetBrains の Kotlin JVM 2.3.0 と IntelliJ Platform Gradle Plugin 2.20.1 は Apache-2.0、JUnit 4.13.2 は JUnit Team の EPL-1.0。IDEA 2026.1 とテスト基盤は JetBrains 提供の開発環境として使用する。これらのツールや IDE、Kotlin 標準ライブラリは配布 ZIP に同梱しない。

## 設定・Java・診断の境界

- JSON の補完と `OutboundPolicyConfiguration` は `outbound-policy.json` が対象。ルート値のない設定はファイル全体にエラーを表示する。Rust の ConfigError の index を JSON 配列の要素に対応付ける。Java の `OutboundHttpCandidate` は先頭行にクライアント ID を指定したファイルだけを検査する。URI 生成から build までのメソッドと所有クラスを解決する。完全修飾名でも解決できない場合やインデックスのない既定プロジェクトでは UNKNOWN を返す。変数や任意の SDK の意味を推測しない。
- `--json ide` は内部用の標準入力プロトコル。応答の version と core は両方とも要求版と一致する JSON 文字列に限る。inspect は設定の原文と通常評価用の入力配列を受け取る。選択した情報を引数や一時ファイルに残さない。標準エラーを破棄し、結果上限は 200 万バイト、入力は 16 MiB 未満、起動後の待機は 5 秒。Inspection はキャンセルを伝播し、レポートは選択時から文書が変わったら結果を表示しない。
- Tools の `OutboundPolicy.Review` はエディターで開いたローカル JSON・JSONL から選択する。review では期間ごとに policy、scope、data の原文を渡す。イベントは Collector、集計済み JSON は read_snapshot で表示許可、期間、版、識別子、件数と下書きの制約を再確認する。集計済みデータの真正性や元イベントとの一致は検証できない。信頼した保存元を使う。
- 違反のキーはクライアント、宛先、メソッド、通常違反またはガード拒否の種別。期間の重複、部分収集、欠損や既存の比較条件の不一致を検出したら分類を抑止する。過去に送信した事実と過去にも違反していた事実を区別する。
- IDEA 同梱の Google Gson 2.13.2（Apache-2.0）を入出力に使用。プラグイン ZIP への再同梱なし。レポートは読み取り専用のプレーンテキストで表示する。
