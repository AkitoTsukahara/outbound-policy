# IntelliJ 連携の選定と再現手順

[CSP Inspector #96](https://github.com/AkitoTsukahara/csp-inspector/issues/96) の責務分離を採用する。判定と理由は Rust コアが生成し、Kotlin/JVM はデータの準備、呼び出し、表示を担当する。#11 では互換性確認に限定し、PSI からの抽出やレポートの表示は #13 で扱う。

## 実行方式

| 候補 | ビルド・配布と OS / CPU | 応答性・キャンセル・障害 |
|---|---|---|
| JNI | Rust cdylib と JNI 境界が必要。OS・CPU ごとのビルド、署名、ロードと更新を管理 | 同一プロセスで起動コストを抑えられる見込み。中断は Rust 側の協調が必要で、ネイティブ障害は IDE に波及し得る |
| JVM 上の Wasm | 純 JVM 実装なら共通 Wasm を同梱できる。ネイティブランタイムなら機種別配布が必要。既存の Node 向け JS バインディングを置き換える ABI とランタイムの選定が必要 | 初期化と境界コピーが発生。時間・メモリ制限と trap の扱いを要検証。ホストの通信機能は与えない |
| CLI 子プロセス（採用） | 既存の Rust CLI を同一リビジョンで別ビルド。ZIP に JVM クラスと固定サンプルを収録。実行環境に合う CLI は利用者が指定 | 起動とファイル入出力が毎回発生。2 件を一括処理し、IDE のバックグラウンドタスクから中断可能。CLI の異常終了を隔離できる |

初期対象は IntelliJ IDEA 2026.1（261.*）、macOS と Linux の x86_64。Windows、arm64、他の IDE は未検証。自動更新、機種別バイナリの同梱、署名、Marketplace への配布は #12 で検討する。個別インストールでは版の不一致が起こり得る。固定例の一致だけでは全 API の互換性やバイナリの真正性は証明できない。

## 登録と境界

- プラグイン ID は `dev.outboundpolicy.idea`、アクション ID は `OutboundPolicy.CheckEvaluator`。ToolsMenu に登録する。必須は com.intellij.modules.platform のみ。Java、PHP、JavaScript、Kotlin の言語プラグインへの依存はない。言語固有機能は任意依存に分離する。
- 管理された絶対パスだけを ProcessBuilder に渡す。シェルを介さず、PATH や開いているプロジェクトから実行ファイルを探さない。プロジェクトの Gradle スクリプトを実行するのは開発者が信頼済みのソースをビルドする場合に限る。
- 一時ディレクトリへ同梱の架空データを展開し、`--json evaluate` だけを呼ぶ。終了コード 1 と期待する JSON 全体の一致を要求する。整形だけが変わっても UNKNOWN となる厳格な比較であり、一般の判定 API として再利用しない。
- 25 ms 間隔で中断を確認し、キャンセル、プロジェクト破棄、起動後 5 秒の期限超過で子プロセスを停止する。終了時に一時ファイルを削除する。エラー時にパス、標準出力、標準エラーを UI に表示しない。

## ビルドと試験

```sh
cargo build --locked -p outbound-policy-cli
cli="$PWD/target/debug/outbound-policy"
cd integrations/intellij
./gradlew -PpolicyCli="$cli" test buildPlugin
```

手元の SDK を使う場合は `-PlocalIdea=/absolute/path/to/IDE`（macOS はアプリ内 Contents）を追加する。依存が取得済みなら `--offline` を使える。[手動確認](../intellij.md) と [試験表](../research/verification.md) も参照。

2026-12-30 に macOS x86_64、IDEA 261.22158.277 のテスト環境で、Rust debug CLI の起動から固定 2 件の照合・後片付けまでを 10 回測定した。初回 437 ms、続く 9 回は 11.9〜18.3 ms（中央値 12.7 ms）。単一環境での参考値で、JNI と Wasm は未測定。入力ごとのプロセス起動は避ける。#13 では変更の集約、古い結果の破棄と一括評価を検討する。

## ビルド依存と帰属

Gradle 9.0.0 Wrapper は Gradle, Inc. の生成物を [Apache-2.0](../../integrations/intellij/gradle/wrapper/LICENSE) と [NOTICE](../../integrations/intellij/gradle/wrapper/NOTICE) 付きで管理する。JetBrains の Kotlin JVM 2.3.0 と IntelliJ Platform Gradle Plugin 2.20.1 は Apache-2.0、JUnit 4.13.2 は JUnit Team の EPL-1.0。IDEA 2026.1 とテスト基盤は JetBrains 提供の開発環境として使用する。これらのツールや IDE、Kotlin 標準ライブラリは配布 ZIP に同梱しない。
