# CLI で送信先と保存済みイベントを検査する

Rust stable でリポジトリのルートからビルドします。ビルド後の CLI は DNS や HTTP を使用しません。

```sh
cargo build --locked -p outbound-policy-cli
op=./target/debug/outbound-policy
"$op" --json --version
"$op" validate examples/billing.json
"$op" --json evaluate examples/billing.json fixtures/observations.jsonl
```

`validate` はスキーマとルールのコンパイルを検査します。`evaluate` は入力順に判定、理由、該当ルール ID を返します。この例は POST を許可し、GET を拒否するため終了コードは 1 です。実際に送信されたかどうかは判断しません。

1 行に 1 件の JSON を指定します。ファイル名の代わりに 1 か所だけ `-` で標準入力を使えます。

```json
{"client":"billing","method":"POST","raw_url":"https://notify.example/v1/invoices","resolution":{"complete":["192.0.2.1"]}}
```

`raw_url` は正規化前の絶対 URL です。機密情報を含む入力は保存や CI ログへの出力を避けてください。`resolution` の省略は `"not_run"`、解決失敗や一部しか取得できない場合は `"incomplete"`、全件が判明している場合だけ `complete` にすべての終端 IP を指定します。

## 保存済みの判定を確認する

診断にはパスと解決 IP が残りません。`audit` は当時の記録を集計します。別の設定で再評価する場合は元の入力を `evaluate` に渡してください。

```sh
d=fixtures/inventory
"$op" audit "$d/policy-1.json" "$d/scope-1.json" "$d/events-1.jsonl"
"$op" inventory "$d/policy-1.json" "$d/scope-1.json" "$d/events-1.jsonl"
"$op" --json diff "$d/policy-1.json" "$d/scope-1.json" "$d/events-1.jsonl" \
  "$d/policy-2.json" "$d/scope-2.json" "$d/events-2.jsonl"
"$op" --json draft "$d/policy-2.json" "$d/scope-2.json" "$d/events-2.jsonl"
```

[対象期間と表示を承認した Origin](../fixtures/inventory/scope-1.json) は信頼できる集計担当者が指定します。[集計条件](inventory.md) に従ってイベントを照合します。`audit` の denied は通常判定の拒否、blocked は遮断動作で、重複し得ます。TCP 接続失敗は `connection_failures` に数え、遮断数には含めません。`draft` は Discovery 専用です。候補は未承認で、設定ファイルを書き換えません。

`diff` は [違反の新規・継続を分類できない場合](inventory.md#差分を違反の分類に使える条件) に終了コード 4 を返します。両期間が同率の標本、重複、逆順の場合でも、他の条件が揃えば探索用の `difference` は残ります。`--json` では `violation_incomparable` で分類できない理由を確認できます。

## CI の終了コード

`--json` で結果を標準出力に、入力・入出力エラーは固定コードの JSON を標準エラーに出します。

| 値 | 意味 |
|---|---|
| 0 | 検査成功、または集計・比較・下書き生成が完了。差分や候補の有無は結果を参照 |
| 1 | evaluate の deny、または audit の拒否・遮断 |
| 2 | 引数、設定、JSON 形式、記録と対象期間の不整合、空の JSONL など |
| 3 | ファイルのオープンや読み書きの失敗 |
| 4 | evaluate の pending・invalid、audit の TCP 接続失敗・判定未確定・送達不明、集計の欠落、比較不能。1 より優先 |

違反を CI で検出する場合は `audit` または `evaluate` を使い、0 以外では処理を止めてください。
