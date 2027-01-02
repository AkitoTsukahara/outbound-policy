# IntelliJ IDEA で送信先を検査する

[English](intellij.en.md)

IntelliJ IDEA 2026.3 系向けの試験版です。信頼したプロジェクトで設定を検証し、Java のリクエスト候補と保存済みの診断を確認できます。実際の接続や送信は行いません。プラグインと Rust CLI は同じ版を使用してください。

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
2. CLI は同じソース版から別にビルドし、他の利用者やプロジェクトが書き換えられない場所に置きます。Settings → Tools → Outbound Policy で実行ファイルの絶対パスを選択します。
3. **Check CLI** で保存前に同梱例を実行します。CLI とコアが要求版と一致し、判定も一致したら Apply で保存します。UNKNOWN の場合は実行権限と版を確認してください。パスはこの IDE 全体で共通です。空欄にして Apply を押すと解除できます。ZIP に CLI は含まれません。設定を省略しても CLI を自動検索・ダウンロードしません。

### CLI の導入と切り戻し

現在の入手経路はソースビルドです。プラグインと同じコミットで次を実行し、表示される `core` と `version` が両方とも `0.1.0` であることを確認してください。初回候補の対象は macOS と Linux の x86_64 です。

```sh
cargo build --release --locked -p outbound-policy-cli
bin="$HOME/.local/lib/outbound-policy/0.1.0"
mkdir -p "$bin"
install -m 755 target/release/outbound-policy "$bin/outbound-policy"
"$bin/outbound-policy" --json --version
shasum -a 256 "$bin/outbound-policy"
printf '%s\n' "$bin/outbound-policy"
```

表示されたパスを設定画面で指定します。VM Options の `-Doutbound.policy.cli=/absolute/path/to/outbound-policy` は設定画面より優先されます。画面から変更する場合はこの引数を削除し再起動してください。版を更新する際は別のディレクトリに導入し、旧 ZIP と CLI を保管してください。問題があれば以前の ZIP と対応する絶対パスに戻し、再起動して自己診断します。開発版は同じ版番号でも応答形式が異なることがあるため、同一コミットの組で利用してください。バージョン照合は実行ファイルの真正性を保証しません。

## 設定を編集する

JSON プラグインを有効にし、[設定例](../examples/billing.json) を `outbound-policy.json` という名前で開きます。二重引用符の中で基本補完を呼ぶと、設定項目名、mode や effect の値を選べます。重複したルール ID や不正なルールは該当のルールに、形式全体の不備はルートに表示されます。未保存の編集内容も検査対象です。

## Java の送信候補を調べる

Java プラグインを有効にし、設定と同じディレクトリの Java ファイルの先頭行でクライアントを指定します。以下はリクエストを組み立てるだけの例です。

```java
// outbound-policy-client: billing
import java.net.URI;
import java.net.http.HttpRequest;

class Billing {
    void example(String destination) {
        HttpRequest.newBuilder(URI.create("https://notify.example/v1/invoices"))
            .POST(HttpRequest.BodyPublishers.noBody()).build();
        HttpRequest.newBuilder(URI.create("https://notify.example/v1/invoices"))
            .GET().build();
        HttpRequest.newBuilder(URI.create(destination)).GET().build();
    }
}
```

JDK を設定すると、最初の URL に `ALLOW candidate · explicit_allow · invoice-notification`、次に `DENY candidate · no_match`、最後の引数に `UNKNOWN` が表示されます。設定を編集すると、同じディレクトリで開いている Java ファイルの再検査を要求します。インデックス作成中は型を確定できません。

- 直接連結した `HttpRequest.newBuilder(URI.create("…"))` と `build()` が対象です。メソッド省略時は GET、明示指定は GET・DELETE・POST・PUT に対応します。名前解決が必要な IP 条件、動的 URL、変数を介した組み立てや未対応の連結は確定できません。
- `newBuilder` や `fetch`、`send`、`get` など一部のメソッド名から未対応の呼び出しを拾います。型を解決できた Java の `Map.get`、`Map.put`、`List.get` は除外します。未解決の呼び出しや動的 URL は弱い警告で UNKNOWN と表示します。完全修飾名でも JDK の型やメソッドを解決できない場合は UNKNOWN です。JDK を設定していない場合など、HTTP 以外の同名メソッドも UNKNOWN になり得ます。任意の SDK や他言語を網羅しません。指摘のない箇所も含め、実際の通信の安全性は保証されません。
- 検査は Settings の Editor → Inspections → Outbound Policy で個別に切り替えられます。ファイルは 100 万文字、1 回の静的評価は 256 件が上限です。

## 期間を比べる

1. [サンプル](../fixtures/inventory) の `policy-2.json`、`scope-2.json`、`events-2.jsonl` をエディターで開きます。比較する場合は末尾が 1 の 3 ファイルも開きます。
2. **Tools → Outbound Policy: Review Local Reports…** で、Current に今回、Previous に前回の設定・観測範囲・診断を順に選びます。診断には JSONL、単一イベント、イベントの JSON 配列、[CLI](cli.md) の `--json inventory` 出力を使えます。各ファイルは 100 万文字以内です。表示を許可する Origin を含む scope は信頼できる管理者のものを選んでください。
3. 読み取り専用の一覧で送信・遮断件数、違反と下書きを確認します。例では notify.example の POST は前回許可されていたため新規違反です。同じクライアント、宛先、メソッドで前回も同種の違反があると継続違反です。通常ルール違反とガード拒否は別に集計します。

期間の重複・逆順、収集率 100% 未満、記録の欠落や[比較条件](inventory.md#差分を違反の分類に使える条件)の不一致がある場合は新規・継続を区別しません。集計済みの JSON から元のリクエストは復元できません。出所を確認したファイルを使用してください。下書きは未承認で、パスや業務上の必要性の確認が必要です。プラグインはルールを追加せず、ファイルも保存しません。

## 画面例

同梱のテストデータを使って IntelliJ のテスト環境で描画した入力欄と比較結果です。実際の配色や配置はテーマと画面サイズにより変わります。

![今回と前回の設定、観測範囲、イベントを選択](images/idea-inputs.png)

![送信先別の集計、未承認候補、新規違反](images/idea-comparison.png)

## プライバシーとサポート

- 信頼したプロジェクトで、検査する設定の本文、対象の Java リテラルから取り出した URL、または選択したレポートの入力を、指定したローカル CLI の標準入力に渡します。URL にはクエリなどの機密情報が含まれる場合があります。信頼できる実行ファイルだけを指定してください。
- プラグインは検査用の入力や結果を独自に保存せず、外部サービスに送信しません。IDE 自体の保存・履歴・同期設定は別途確認してください。信頼していないプロジェクトでは設定と Java の検査、レポート閲覧を行いません。固定語の補完と、同梱した例だけで動く自己診断はプロジェクトの内容を CLI に渡しません。
- [MIT ライセンス](../LICENSE) で提供します。一般の質問は [Issues](https://github.com/AkitoTsukahara/outbound-policy/issues)、脆弱性の疑いは [セキュリティ報告手順](../SECURITY.md) に従って Issue から公開可能な概要のみで連絡してください。実際の設定や診断データを添付しないでください。

[プライバシー方針](../PRIVACY.md) · [サポート方針](../SUPPORT.md)
