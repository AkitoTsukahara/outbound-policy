# IntelliJ IDEA でローカルの評価器を確認する

IntelliJ IDEA 2026.1 系向けの試験版です。プラグインに入っている 2 件のサンプルで、ローカルの Rust CLI が期待どおりの結果を返すか確認できます。プロジェクトのコードを解析したり、本番の HTTP 通信を制御したりする機能はありません。

## ソースから試す

macOS または Linux の x86_64 環境に Rust stable と JDK 21 を用意し、リポジトリのルートから実行します。初回のビルドには Gradle や IDE などのダウンロードが必要です。

```sh
cargo build --locked -p outbound-policy-cli
cli="$PWD/target/debug/outbound-policy"
cd integrations/intellij
./gradlew -PpolicyCli="$cli" runIde
```

起動した検証用 IDE の **Tools → Outbound Policy: Check Local Evaluator** を選択します。診断は手動で実行し、プロジェクトのファイルを読みません。外部への送信も行いません。

| サンプル | 期待する通常判定 | 理由 | 一致したルール |
|---|---|---|---|
| POST | ALLOW | explicit_allow | invoice-notification |
| GET | DENY | no_match | なし |

**UNKNOWN** は確認できなかったことを示します。キャンセルした場合や、CLI が存在しない、実行できない、5 秒以内に応答しない、結果が想定と異なる場合に表示します。サンプルの ALLOW は実際の送信先の安全性を保証しません。

## ZIP を手元の IDE に入れる場合

1. 上記の integrations/intellij ディレクトリで `./gradlew buildPlugin` を実行し、生成した `build/distributions/outbound-policy-idea-0.1.0.zip` を Plugins の Install Plugin from Disk で選択します。
2. CLI は同じソース版から別にビルドし、他の利用者やプロジェクトが書き換えられない場所に置きます。Help の Edit Custom VM Options で `-Doutbound.policy.cli=/absolute/path/to/outbound-policy` を 1 行追加して再起動します。
3. Tools メニューの診断で結果を確認します。ZIP に CLI は含まれません。設定を省略しても CLI を自動検索・ダウンロードしません。
