# IntelliJ IDEA で送信先を検査する

IntelliJ IDEA 2026.1 系向けの試験版です。信頼したプロジェクトで設定を検証し、Java のリクエスト候補と保存済みの診断を確認できます。実際の接続や送信は行いません。プラグインと Rust CLI は同じ版を使用してください。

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

JDK を設定すると、最初の URL に `ALLOW candidate · explicit_allow · invoice-notification`、次に `DENY candidate · no_match`、最後の引数に `UNKNOWN` が表示されます。設定変更後に表示が古い場合は対象の Java ファイルで再検査してください。

- 直接連結した `HttpRequest.newBuilder(URI.create("…"))` と `build()` が対象です。メソッド省略時は GET、明示指定は GET・DELETE・POST・PUT に対応します。名前解決が必要な IP 条件、動的 URL、変数を介した組み立てや未対応の連結は確定できません。
- `newBuilder` や `fetch`、`send`、`get` など一部のメソッド名から未対応の呼び出しを拾います。型を解決できた Java の `Map.get`、`Map.put`、`List.get` は除外します。未解決の呼び出しや動的 URL は弱い警告で UNKNOWN と表示します。JDK を設定していない場合など、HTTP 以外の同名メソッドも UNKNOWN になり得ます。任意の SDK や他言語を網羅しません。指摘のない箇所も含め、実際の通信の安全性は保証されません。
- 検査は Settings の Editor → Inspections → Outbound Policy で個別に切り替えられます。ファイルは 100 万文字、1 回の静的評価は 256 件が上限です。

## 期間を比べる

1. [サンプル](../fixtures/inventory) の `policy-2.json`、`scope-2.json`、`events-2.jsonl` をエディターで開きます。比較する場合は末尾が 1 の 3 ファイルも開きます。
2. **Tools → Outbound Policy: Review Local Reports…** で、Current に今回、Previous に前回の設定・観測範囲・診断を順に選びます。診断には JSONL、単一イベント、イベントの JSON 配列、[CLI](cli.md) の `--json inventory` 出力を使えます。各ファイルは 100 万文字以内です。表示を許可する Origin を含む scope は信頼できる管理者のものを選んでください。
3. 読み取り専用の一覧で送信・遮断件数、違反と下書きを確認します。例では notify.example の POST は前回許可されていたため新規違反です。同じクライアント、宛先、メソッドで前回も同種の違反があると継続違反です。通常ルール違反とガード拒否は別に集計します。

期間の重複・逆順、収集率 100% 未満、記録の欠落や[比較条件](inventory.md#差分を違反の分類に使える条件)の不一致がある場合は新規・継続を区別しません。集計済みの JSON から元のリクエストは復元できません。出所を確認したファイルを使用してください。下書きは未承認で、パスや業務上の必要性の確認が必要です。プラグインはルールを追加せず、ファイルも保存しません。
