# outbound-policy 製品仕様

2026-12-30 ｜ [ロードマップ #1](https://github.com/AkitoTsukahara/outbound-policy/issues/1) · [製品調査 #2](https://github.com/AkitoTsukahara/outbound-policy/issues/2) ｜ MVP の採用方針

**既存のサーバーアプリで、どのクライアントがどこへ通信しているかを棚卸しし、必要な通信だけを人が承認できるようにする。** 最初の対象は Rust の HTTP クライアント。Webhooks や外部 API の追加に伴う意図しない送信を減らし、許可の根拠を後から確認できるようにする。

[競合比較と選定根拠](docs/research/oss-comparison.md) · [脅威モデルと設計判断](THREAT_MODEL.md) · [実測結果と受け入れ試験](docs/research/verification.md)

## 1. 何を制御するか

| 担当 | 入力と出力 | 責務の境界 |
| --- | --- | --- |
| Rust コア | `Policy` と `RequestObservation` から `Decision` と `ReasonCode` を返す | 同じ入力なら同じ結果。時刻と解決結果も入力で受ける。DNS・HTTP・ファイル・IDE に依存しない |
| 実行時アダプター | 呼び出しを捕捉し、解決・接続・送信を管理 | Tokio・rustls・Hyper を使う HTTPS 直結の専用クライアント。送信前に peer を照合する |
| ローカル集計 | マスク済みイベントを集約し、差分と候補を出力 | 利用者の設定を自動で更新しない。外部テレメトリは既定で無効 |
| [CLI](docs/cli.md) | validate、evaluate、audit、inventory、diff、draft と JSON 出力 | ネットワークなし。保存済み診断と再評価用の生入力を分離。CI では違反を 1、入力エラーを 2、I/O エラーを 3、未確定を 4 で返す |
| [Node.js・PHP](docs/integrations.md) | Node.js の Wasm 評価と、両言語の明示的な固定宛先 JSON POST | 通常判定は Rust と共通。実際の送信は別プロセスの専用 HTTPS クライアントで enforce のみ。既存通信は捕捉しない |

保護範囲は対応アダプターを通過するリクエストだけ。直接生成したクライアント、独自通信を行う SDK、生 socket、別プロセスは対象外。強制範囲を広げるには実行環境側の出口制御を併用する。

## 2. Baseline — 許可する通信を定義する

### ルールの意味

- 設定にはスキーマ版、ポリシー版、モードを必須とする。モード省略、未知のキー・版、重複 ID、矛盾する必須項目は設定エラー。初期化を拒否し、全許可や観測モードへの自動切替は行わない。
- 通常ルールは安定 ID、`allow` または `deny`、対象クライアント、Origin、メソッド集合を必須とする。パス完全一致と宛先 IP/CIDR 集合は任意。項目間は AND、同一集合の要素間は OR。別ルールの条件をつなぎ合わせない。
- Origin は scheme、正規化したホスト、実効ポートの組。省略時は HTTPS 443、HTTP 80。IP リテラルも完全一致で扱う。ホストの部分一致・ワイルドカード・正規表現は MVP では設定エラー。詳しい入力制限は脅威モデルに従う。
- メソッドは大文字小文字を区別し、GET は HEAD を含まない。パス指定なしは全パスを許す。指定時は送信するパスと完全一致し、末尾のスラッシュも区別する。クエリは照合対象外とし、フラグメント付き入力は拒否する。パス制限は送信先サーバーの認可を代替しない。
- IP 制約は Origin に追加する条件。名前解決の結果で許可と拒否が変わり得る場合は `needs_resolution`。一致し得るルールが IP 条件付き deny しかなければ、解決前は `deny / no_match` とし、ルール ID は返さない。解決後、allow は全候補が同じルールの許可範囲内にあるときだけ一致し、deny はいずれかが対象なら一致する。IP を指定しなくても接続ガードは有効。
- 明示 deny が allow に優先し、一致なしは `deny / no_match`。同じ効果で複数一致した場合は ID 昇順で全件を返す。ルールの並べ替えで結果を変えない。組織の内部接続例外は通常ルールと別に審査する。

### Rust コアの入力形式

- `origin` は `scheme://host[:port]` の形式とし、末尾のスラッシュやクエリを含めない。ルールと観測 URL は同じパーサーで正規化する。観測 URL にパスがなければ `/` とする。
- `path` には送信時の ASCII パスを指定する。非 ASCII 文字は UTF-8 のパーセント符号化を使う。パーサーが書き換えるパスや、符号化されたドット、区切り、制御文字、パーセント自体は拒否する。
- `ips` は IP リテラルまたは CIDR の空でない配列。CIDR はネットワークアドレスで指定する。IP 条件では IPv4 射影 IPv6 を IPv4 として扱う。Origin の IPv4 と IPv6 は区別する。
- 未解決は `Resolution::NotRun`、不完全な取得は `Incomplete`、全候補は `Complete` で渡す。空の結果や不完全な取得は `invalid / dns_incomplete`。IP リテラルでは `NotRun` を使う。
- `evaluate_with_url` はアダプターが解釈した URL も受け取り、元の入力と正規化後の URL が異なれば `invalid / parser_mismatch` を返す。Host ヘッダーや実際の接続先は実行時に別途検査する。

### 設定例

請求処理のクライアントから、通知先の HTTPS エンドポイントへ POST する一経路を審査する。以下は [JSON v1](ARCHITECTURE.md) の設定例。

```json
{
  "schema_version": 1,
  "policy_version": "billing-07",
  "mode": "report_only",
  "rules": [
    {
      "id": "invoice-notification",
      "effect": "allow",
      "client": "billing",
      "origin": "https://notify.example",
      "methods": ["POST"],
      "path": "/v1/invoices"
    }
  ]
}
```

上の例で `POST /v1/invoices` は許可候補、`GET /v1/invoices` や別ポートは `no_match` になる。Report-only では後者もガードを通れば送信される。前者でも解決先に未承認の内部 IP が含まれれば送信しない。

### 評価と実行を区別する

`policy_decision` は通常ルールの結果、`guard_decision` は接続要件の結果、`action` は実際の制御を示す。送信後の成功・失敗は別途 `outcome` に記録する。通常評価はモードで変えない。

| 通常評価 | 接続ガード | Discovery | Report-only | Enforce |
| --- | --- | --- | --- | --- |
| allow | pass | 送信・集計 | 送信・集計 | 送信・集計 |
| deny または no_match | pass | 送信・集計 | 送信・違反通知 | 遮断・違反通知 |
| 任意 | block または判定不能 | 遮断・理由通知 | 遮断・理由通知 | 遮断・理由通知 |
| 入力不正・評価不能 | 未実施を含む | 遮断 | 遮断 | 遮断 |

この表は結果の優先関係を示す。Enforce で通常拒否が確定した場合は DNS の前で終了し、ガードの未実施部分を `not_run` とする。オフラインで許可の可否を決めるための解決結果が不足している場合は保留とし、送信許可に変換しない。

**Report-only は SSRF 防御を保証しない。** 通常ルール違反でも公開先への送信が起きる。Discovery でも危険な接続は止まるため、導入によって既存の内部通信が中断し得る。

## 3. Differentiation — 観測から継続管理まで

| 段階 | 利用者がすること | 製品の出力と次の判断 |
| --- | --- | --- |
| Discovery | 検証環境で通常処理、バッチ、エラー経路を実行する | クライアント × Origin ごとの初回・最終時刻、回数、メソッド、判定内訳。未観測の業務を明記する |
| 下書きレビュー | 所有者が用途、送信データ、必要範囲を確認する | 実送信を確認できた公開先だけを候補にする。拒否、送信不明、内部例外は別表。自動承認・ワイルドカード化をしない |
| Report-only | 候補を明示的に設定し、同じ業務範囲を再観測する | 違反理由と該当 ID を確認。新規送信を承認するか呼び出しを修正する。違反中も送信される点を表示する |
| Enforce | 担当者が対象、版、切戻し先を確認して適用する | 未許可通信を止める。障害時はレビュー済みの旧版を再適用し、接続ガードを維持する |
| 定期棚卸し | 同条件の期間を比較し、未使用候補と例外期限をレビューする | 新規・継続・今回未観測を区別。未観測だけを理由に削除しない |

**移行の目安** は、対象業務が一巡し、未分類の違反と未解決のガード拒否がなく、イベント欠損の有無を説明できること。モード変更は常に人が決める。例として、月末バッチが未実行の週次観測から月末用ルールを消してはいけない。

### 診断イベントの読み方

- `notification` は `none`、`policy_violation`、`guard_blocked`、`connection_failed` のいずれか。ガード拒否を優先し、通常判定と該当 ID は別に保持する。入力不正では通常判定に理由が残り、ガードは `not_run` となる。
- `Labels` に登録されたクライアント ID と呼び出し箇所 ID だけを表示する。メソッドは GET、HEAD、POST、PUT、DELETE、PATCH、OPTIONS、TRACE、CONNECT 以外を UNKNOWN とする。設定の版、ルール ID、登録ラベルには機密を含めない。
- 明示登録した公開 Origin はガード通過時だけ表示する。内部例外を使った場合は `internal_exception` が真となり、公開用の登録があっても別名にする。入力不正は unknown とする。
- 既定の別名は 1 つの Diagnostics インスタンス内で正規化した Origin ごとに割り当てる。上限 4096 件を超えた新規宛先は unknown にする。別インスタンスの同じ別名を同一ホストと見なさない。別のプロセスで同じ宛先を照合する場合は [鍵付き別名](docs/inventory.md) を使用する。

### 診断と差分の契約

- イベントはスキーマ版、ポリシー版、時刻、モード、クライアント ID、正規化した通信先、メソッド、判定、安定した理由コード、ルール ID、制御と結果を保持する。呼び出し箇所は登録済み ID のみ任意で付与する。
- 既知の公開先は Origin まで。未知・内部・機密ホストはローカルで安定した別名に置換し、対応表は分離する。復元できない別名は手動確認に回す。生 URL、パス、クエリ、userinfo、ヘッダー、本文、例外文字列を出さない。
- パスを記録しないため、候補のパス範囲は「要確認」とする。人が明示的に範囲を選ぶまで設定として読み込めない形式にする。欠損を全パス許可に変換しない。
- 比較単位は環境、対象クライアント、業務範囲、期間、収集率、ポリシー版を添える。版だけが違う場合は宛先の増減と判定変更を分ける。観測範囲や別名の対応が違う場合は比較不能を表示する。
- [探索用の差分と違反の分類](docs/inventory.md#4-前回と比較する) は共通の比較結果を使う。違反の新規・継続を分類するには両期間とも収集率 100% で、前回の終了が今回の開始以前であることを追加条件とする。分類できない場合は CLI の diff が終了コード 4 を返し、IDE では比較なしと表示する。
- Java の候補検査では解決済みの Map.get、Map.put、List.get を除外する。動的 URL や未解決の呼び出しは弱い警告で UNKNOWN とする。
- 同じ入力から順序の安定した JSON とテキストを生成する。ローカル出力またはコールバックに限定し、保存失敗は欠損カウンターで通知する。通知失敗を通信再試行の理由にしない。

## 4. MVP と後続範囲

| 範囲 | 採用する機能 | 完了を判断する証拠 |
| --- | --- | --- |
| MVP 基盤 [#4](https://github.com/AkitoTsukahara/outbound-policy/issues/4)・[#5](https://github.com/AkitoTsukahara/outbound-policy/issues/5) | 純粋な Rust コア、設定検証、完全一致と IP/CIDR、判定理由 | 通信なしの共通 fixture で再現可能。実装前にライセンスと公開方針を決定 |
| MVP 実行時 [#6](https://github.com/AkitoTsukahara/outbound-policy/issues/6)・[#9](https://github.com/AkitoTsukahara/outbound-policy/issues/9) | 1 種の検証済みアダプター、HTTPS 直結、接続ごとの IP 固定、リダイレクト自動追従なし、限定的な内部例外 | 隔離環境で拒否先への接続ゼロ、許可先・TLS 名・送信内容の一致を記録。制御できない経路は非対応 |
| MVP 運用 [#7](https://github.com/AkitoTsukahara/outbound-policy/issues/7)・[#8](https://github.com/AkitoTsukahara/outbound-policy/issues/8) | 3 モード、機密除去、ローカル集計、レビュー用候補、2 期間の差分 | 同一 fixture でモード別の送信数・通知数・出力を照合。候補の自動反映ゼロ |
| [#10](https://github.com/AkitoTsukahara/outbound-policy/issues/10) | CLI、Wasm/JS、Node.js・PHP Webhook | 同じ入力での判定一致、配布物の導入、送信前の遮断 |
| [#11](https://github.com/AkitoTsukahara/outbound-policy/issues/11) | [IntelliJ IDEA 2026.3（263.*）の手動診断 I01](docs/intellij.md) | 指定済みのローカル CLI で固定例の判定、理由、ルール ID を照合。実行不能、差異、キャンセル時は UNKNOWN。本番通信の制御対象外 |
| [#13](https://github.com/AkitoTsukahara/outbound-policy/issues/13) | [設定補完・検証、Java の HTTP 候補、ローカル診断の閲覧](docs/intellij.md) | 信頼済みプロジェクトで実行。理由・ルール ID と位置を表示。動的・未対応は UNKNOWN。比較可能な 2 期間だけ違反を分類し、下書きは未承認のまま表示 |
| [#53](https://github.com/AkitoTsukahara/outbound-policy/issues/53) | Rust ライブラリの単体配布（R21） | outbound-policy-core は Rust 1.88 以上で使用する。展開した crate 単体で README の例、共通判定、請求通知の例を再現する。 |
| [#12](https://github.com/AkitoTsukahara/outbound-policy/issues/12) | [共通回帰試験と性能測定](docs/research/release-candidate.md)、[配布手順](docs/development/release.md) | 同一版の判定・理由・ルール ID、機密除去、接続試験、同梱物を検査。候補作成と外部公開は別の判断とする |

MVP はライブラリで導入から棚卸しまでを一巡できる範囲とする。配布前の試験と制約はリリース候補ごとに記録する。平文 HTTP の本番利用、自動追従、proxy、接続共有、HTTP/2・3、ワイルドカードは個別に安全条件を検証してから拡張する。HTTP の Origin 判定はコアで扱い、本番ガードでは拒否する。

## 診断イベント v2

- TCP 接続に失敗して HTTP を送れなかった場合は `guard_decision=incomplete`、`action=not_sent`、`outcome={"failed":"connection_failed"}`、`notification=connection_failed` とする。通常ルールの判定は保持する。ガード通過・遮断のいずれにも数えず、監査では終了コード 4 を返す。禁止 IP や TLS 検証の失敗は引き続きガード遮断とする。
- レコーダー内の連番は宛先の集計キーに使わない。単発の Webhook では既定で宛先を unknown にする。非公開の宛先を照合するときは管理者が指定した共通鍵の別名を使い、観測期間の識別子と一致することを検証する。

## 診断の共有と保存形式

- 同じ `&Diagnostics` で複数の送信を並行実行できる。連番表の更新だけをロックし、名前解決、接続、応答待ち、コールバックでは保持しない。記録失敗は共有カウンターに加算する。
- 集計 v3 は送信済みかつ no_match の同時成立件数を行とメソッドごとに保持する。下書きの生成と再読込で同じ条件を適用する。[移行方法](docs/inventory.md#旧形式の記録)を参照。
- 単発 Webhook の応答は [プロトコル v1](docs/integrations.md#送信結果の確認) に従う。未知の版や矛盾した結果から送信成否を推定しない。

## npm パッケージと Webhook の版照合

`@akito_tsukahara/outbound-policy` は Node.js 22 以降で利用する。オフライン判定用 Wasm を同梱し、Webhook の送信は別置きの同版バイナリに限定する。`outbound-policy-webhook --version` は設定・標準入力を読まずに version、core、protocol_version を JSON で返す。導入時に管理者が版を照合する。[確認手順](docs/development/npm.md)に従い、同じ tgz で ESM・CommonJS と TypeScript を検証する。

## IntelliJ と CLI の互換性

自己診断、設定・Java 検査、レポート閲覧は共通の `--json ide` を使う。成功応答の version と core がともにプラグインの要求版に一致するときだけ結果を採用する。旧形式、欠落、不一致、実行失敗は UNKNOWN。自己診断ではさらに固定例の全判定を照合する。CLI の自動取得・署名鍵の組み込み・審査提出は行わない。

### IDE-38 設定変更とインデックス作成

インデックス作成中は Java のメソッド解決を呼び出さず、検査が走った場合も UNKNOWN とする。設定文書の更新確定後は同じディレクトリで開いている Java を再検査の対象とする。対象選択は InspectionTest.testPolicyChangeScope で確認する。

### IDE-40 ローカル CLI 設定

Settings → Tools → Outbound Policy に保存するのはこの IDE の実行ファイルの絶対パスだけとする。プロジェクト設定から実行先を採用しない。空欄で解除し、空でない JVM プロパティ outbound.policy.cli があれば優先する。未保存の候補に対する Check CLI は同梱例だけを使う。CliConfigurableTest と EvaluatorCheckTest で検証する。
