# URL 解析の実測とアダプター受け入れ試験

2026-12-30 ｜ [製品仕様](../../SPEC.md) · [脅威モデル](../../THREAT_MODEL.md) · [競合調査](oss-comparison.md)

## 1. 実測済み — Node.js の URL 解析

ローカルの Node.js v22.18.0 で、ネットワークを使わず標準の `new URL(input)` を実行した。出力は `origin`、`pathname`、`username` の有無。右端だけが本製品の設計判断である。予約ドメインと文書用アドレスを使用した。

| 入力 | origin またはエラー | pathname | username あり | 本製品での取り扱い |
| --- | --- | --- | --- | --- |
| `HTTPS://API.EXAMPLE.COM:443/v1` | `https://api.example.com` | `/v1` | false | 既定ポートと大文字小文字を正規化 |
| `https://api.example.com:8443/` | `https://api.example.com:8443` | `/` | false | 443 とは別 Origin |
| `https://BÜCHER.example/` | `https://xn--bcher-kva.example` | `/` | false | IDNA 変換後の名前を比較 |
| `https://api.example.com./` | `https://api.example.com.` | `/` | false | 末尾ドットのため拒否 |
| `https://api.example.com:/` | `https://api.example.com` | `/` | false | 空ポートのため解析前に拒否 |
| `https://api.example.com:65536/` | `ERR_INVALID_URL` | — | — | 範囲外で拒否 |
| `https://[2001:0db8:0:0::1]:443/` | `https://[2001:db8::1]` | `/` | false | 同一 IP に正規化。文書用なので実接続は拒否 |
| `https://api.example.com/a/../b` | `https://api.example.com` | `/b` | false | 生のドットセグメントを検知して拒否 |
| `https://user@api.example.com/` | `https://api.example.com` | `/` | true | userinfo を検知して拒否 |

Node.js v24.2.0 でも全 9 件の結果が一致した。9 件中 8 件は URL を生成し、1 件は例外になった。**空ポートと userinfo の有無は origin だけから復元できず、ドットセグメントは pathname でも失われる。** 生入力を受け取る境界で検査し、その後に本番アダプターと解析結果を比較する必要がある。この実験から Rust や競合製品の動作は判断できない。

### 再現用スクリプト

出力に入力値を含むため、以下の固定データだけを使う。実運用の URL は入力しない。

```js
const inputs = [
  'HTTPS://API.EXAMPLE.COM:443/v1',
  'https://api.example.com:8443/',
  'https://BÜCHER.example/',
  'https://api.example.com./',
  'https://api.example.com:/',
  'https://api.example.com:65536/',
  'https://[2001:0db8:0:0::1]:443/',
  'https://api.example.com/a/../b',
  'https://user@api.example.com/'
]
console.log(process.version)
for (const input of inputs) {
  try {
    const u = new URL(input)
    console.log([input, u.origin, u.pathname, !!u.username].join(' | '))
  } catch (e) { console.log(input, e.code) }
}
```

## 2. Rust コアの検証と実接続の試験方法

[URL 入力例](../../fixtures/urls.json) と [評価テスト](../../crates/core/tests/evaluate.rs) で U01〜U05 の URL 処理と P01〜P04 を確認した。再現コマンドは `cargo test -p outbound-policy-core --locked`。文書用 IP の allow は通常ルールへの一致だけを示す。専用クライアントでは Host を設定する API を公開せず、第 4 節で受信した Host を照合する。

以下は [#5](https://github.com/AkitoTsukahara/outbound-policy/issues/5)〜[#9](https://github.com/AkitoTsukahara/outbound-policy/issues/9) と [#12](https://github.com/AkitoTsukahara/outbound-policy/issues/12) で実行する受け入れ条件。実施済みの範囲は第 4 節に記載する。試験 ID は共通 fixture と結果の照合に使う。

### 試験環境と観測点

1. **コア単体**では設定版、評価時刻、入力 URL、クライアント名、解決候補を固定する。ネットワークと時刻取得を禁止し、3 モードで同じ通常評価が返ることを確かめる。
2. **隔離統合試験**では外部への経路を閉じ、制御できる DNS、TLS サーバー、転送応答用サーバー、接続を受けてはならない監視用サーバーを用意する。DNS は候補列・応答順序・失敗を指定できるものとする。実在の外部サービスやクラウドのメタデータには接続しない。
3. **分類と実接続を分ける。** 本番アドレス分類器は数値データだけで試験する。公開先を模す統合試験では、テスト専用の隔離経路にだけ合成アドレスを割り当てる。本番ガードの無効化フラグを追加しない。テスト用注入に依存する結果と、本番設定のまま確認した結果を区別する。
4. **独立した記録**として、resolver の呼び出しと候補、connect 試行先、サーバーの accept 数、TLS の照合名、HTTP 受信件数、送信側の判定を試験 ID で突き合わせる。DNS の A と AAAA は別の問い合わせになり得る。検査後に別の名前解決が起きていないことを確認する。
5. **不合格条件**は、拒否先への意図しない接続試行、送信前エラー後の HTTP データ、観測していないガード通過の記録、機密値の出力。送信側のログだけで合格にしない。HTTP が 0 件でも TCP 接続が 0 件とは限らない。

以下の「接続ゼロ」は対象先への connect 試行と accept がともに 0 件、「HTTP ゼロ」は対象先への HTTP ヘッダー・本文の送信が 0 件を意味する。正常系はガードを通る HTTPS 直結で、明記がなければ Enforce とする。

## 3. 入力とルール評価

| ID | 入力・条件 | 期待値と確認箇所 |
| --- | --- | --- |
| U01 | 実測表の 9 件を本番パーサーとアダプターに渡す | 右端の結果と一致。解析差があれば拒否。入力不正時は DNS・接続ゼロ |
| U02 | 同じホストの HTTPS 省略・443・8443、HTTP 省略・80 | 既定ポート同士のみ同一。HTTP は本番ガードが拒否 |
| U03 | IDN と対応する ASCII、似た別ラベル、親と子ドメイン | 正規化後の完全一致のみ許可候補。部分一致を認めない |
| U04 | ホスト欠落、相対 URL、空白・制御文字、非 HTTP scheme、IPv6 ゾーン指定、非標準 IP 表記 | 全モードで入力拒否。エラーに生 URL を含めない |
| U05 | `/v1` と `/v1/`、クエリ付き、符号化された曖昧な区切り、別の Host 指定 | パス境界を保存し、クエリは判定外。曖昧なパスや Host 上書きは拒否 |
| P01 | 同じ Origin への GET と HEAD、別クライアント、異なるパス | 1 ルールですべての条件が揃う場合だけ allow |
| P02 | allow と deny が同時一致。順序を反転 | 常に explicit_deny、同じ ID 順。Enforce は DNS 前に終了できる場合は問い合わせない |
| P03 | 空ルール配列、欠落したモード、重複 ID、未知の版、ワイルドカード | 正常な空配列は no_match。残りは設定エラー。暗黙に Discovery にしない |
| P04 | IP 条件のある名前に対し、未解決、全件一致、一部不一致、deny 該当候補あり | 順に保留、allow、許可不成立、deny。複数の allow を合成しない |

## 4. DNS・内部例外・実接続

### #6 の検証範囲

[2026-12-30 の隔離試験](https://github.com/AkitoTsukahara/outbound-policy/actions/runs/52725119079) は Linux の外部経路がないネットワーク名前空間で実行した。設定版は test、モードは Report-only。resolver の応答は固定データで、TCP、rustls による TLS と HTTP/1.1 の送受信には実ソケットを使った。[試験用アダプター](../../crates/guard/tests/isolated.rs) と [依存版・契約](../development/connection-guard.md) を参照。

| 対象 | 実測と判断 |
| --- | --- |
| G01・G04・G06 | 公開扱いと承認済み内部の各要求で resolve、connect、accept、HTTP 受信が各 1 回。次回の応答が禁止先に変わると追加接続なし |
| G02・G03・G07 | 混在、不完全、期限切れは接続試行なし。拒否先の監視ソケットに接続なし |
| G08・G09 | 注入した peer 不一致と証明書名不一致は各 accept 1 回、HTTP 受信 0 件。正常時は SNI と Host を照合 |
| G12 | 応答前の切断は HTTP 受信 1 件、delivery_unknown。自動再送なし |
| G13・G14 | 301、302、303、307、308 の各要求につき resolve、connect、HTTP 受信は各 1 回。明示的な次の要求は新しく審査 |

[通常試験](../../crates/guard/tests/guard.rs) では 3 モード、IPv6、NODATA 相当の空の片系、G05 の境界、G10 の非対応経路、G11 のインスタンス変更・失効を検査する。この段階の resolver は固定値を返す。

### #9 の公開 HTTPS クライアント

[公開 API の隔離試験](../../crates/https/tests/https_isolated.rs) を [Linux のネットワーク名前空間](../../scripts/test-isolated.sh) で単独実行する。設定版は test。実際の TCP、DNS メッセージ、TLS、HTTP/1.1 を使い、DNS の応答内容と信頼する試験証明書だけを制御する。名前空間内の TCP ActiveOpens の増分、DNS サーバーが受け取った質問、各サーバーの受信、イベントを突き合わせる。外部経路はない。

[初回実測 71d15a3](https://github.com/AkitoTsukahara/outbound-policy/actions/runs/52743713477) では次の結果を確認した。DNS 欄は A・AAAA を載せる TCP 接続数。HTTP 欄は宛先が受け取った要求数。いずれも 1 要求あたりの値。

| 条件 | DNS | 宛先 TCP | HTTP |
| --- | ---: | ---: | ---: |
| 全モードの許可、Discovery・Report-only の通常違反 | 1 | 1 | 1 |
| Enforce で no_match または explicit_deny が確定 | 0 | 0 | 0 |
| 未承認の内部 IP、禁止候補の混在、AAAA の SERVFAIL、CNAME 矛盾 | 1 | 0 | 0 |
| 承認済み内部宛先、IPv6 のみの応答 | 1 | 1 | 1 |
| 証明書名の不一致 | 1 | 1 | 0 |
| 応答前の切断、301・302・303・307・308 | 1 | 1 | 1 |

[追加試験 1dfdb7f](https://github.com/AkitoTsukahara/outbound-policy/actions/runs/52744047074) では IP リテラルで DNS 接続 0 件、A と AAAA の両方がある場合に宛先接続 1 件、先頭候補の接続失敗時に代替候補への接続 0 件を確認した。別要求として明示した拒否対象の転送先は DNS・宛先接続とも 0 件だった。
正常時は SNI、Host とポート、パスとクエリ、Authorization、POST 本文を受信側で照合した。診断に機密マーカーが残らないことも確認した。別途 [初期化テスト](../../crates/https/tests/init.rs) で環境 proxy と未対応経路を拒否する。OS の透過転送、組織ごとの経路、実運用 DNS の可用性、外部サービスの動作は試験対象外。

### 受け入れ条件

| ID | 条件 | 期待値と確認箇所 |
| --- | --- | --- |
| G01 | 公開扱いの A のみ、AAAA のみ、両方、CNAME 経由 | 片方が正規 NODATA でも他方が有効なら継続。選んだ検査済み IP・実効 port だけに接続し HTTP 1 件 |
| G02 | 許可候補と未許可の内部候補が同時に返る。順序も反転 | 全モードで address_forbidden。両候補とも接続ゼロ |
| G03 | 全件空、片方のタイムアウト、SERVFAIL、途中で解決失敗 | dns_incomplete、接続ゼロ。部分成功を採用しない |
| G04 | 検査後に resolver の次の応答が変わる | 同一要求で再解決なし。次の独立要求では再解決して新候補を検査し、禁止先なら接続ゼロ |
| G05 | IPv4 と射影 IPv6、IP リテラル、特殊用途 CIDR の先頭・末尾・隣接値 | 同じ実質 IP は同分類。リテラルは DNS なし。分類表の境界を最長一致で確認 |
| G06 | 内部宛先に有効な組織例外と通常 allow。続いて片方ずつ除く | 両方揃う場合だけ接続。片方欠落時は Discovery と Report-only を含め接続ゼロ |
| G07 | 例外期限の直前・同時刻・直後、時計不明、環境・port 相違、例外不可の宛先 | 期限前かつ全条件一致のみ許可。期限境界以降と例外不可範囲では接続ゼロ |
| G08 | 許可先と異なる peer を返すテスト用コネクター | peer_mismatch、切断、HTTP ゼロ。接続済みの事実を記録する |
| G09 | 正しい IP だが証明書の名前が異なる。正常な証明書でも再試験 | 名前不一致は TLS 失敗・HTTP ゼロ。正常時は元の DNS 名で SNI・証明書・Host が一致 |
| G10 | 環境 proxy、明示 proxy、呼び出し側の名前解決上書き、未対応 transport | ガードを保証できなければ初期化失敗。proxy 必須時の無断直結もゼロ |
| G11 | 同じ IP を返す別 Origin、同一 Origin で設定版変更、例外失効 | 以前の接続・認可を引き継がない。変更後の拒否要求による HTTP 受信ゼロ |
| G12 | 接続失敗、プロトコル上の再試行要求、応答前の切断 | 未検査の候補・別経路への自動再試行なし。送信状態が曖昧なら delivery_unknown |
| G13 | 301・302・303・307・308、相対・絶対 Location、別 Origin・内部・降格・循環 | 初回の 3xx を返す。転送先への DNS・接続・資格情報・本文はすべてゼロ |
| G14 | アプリが Location を使って別の要求を明示的に発行 | 新規要求として再評価。元の認証情報を自動付与しない。禁止された転送先は接続ゼロ |

## 5. モードと証跡

[隔離試験の結果](https://github.com/AkitoTsukahara/outbound-policy/actions/runs/52726385678) では、[同一の HTTPS 試験環境](../../crates/guard/tests/isolated.rs) で下表の 15 ケースが一致した。設定版は billing-07。許可対象、未登録、明示拒否の 3 クライアントを同一設定に置き、モードだけを切り替えた。M04 は未承認内部 IP、M05 は不完全な解決結果を注入した。送信時はサーバーの HTTP 受信とイベントの一致を確認し、遮断時は接続試行と受け入れの両方がないことを確認した。

[診断の通常試験](../../crates/guard/tests/diagnostics.rs) は E01 と E02 のコールバック部分を検証する。機密値のマーカーはイベント JSON に出現せず、コールバックの失敗時も通信結果を保持して欠損を 1 件ずつ数えた。[棚卸しの試験](../../crates/inventory/tests/inventory.rs) では [2 期間の固定データ](../../fixtures/inventory) を使い、E01〜E04 の集計・下書き部分を検証した。未登録 Origin と不正な項目の拒否、機密マーカーの非出力、欠損時の比較停止、入力順を逆転した JSON・テキストの一致、承認前の候補を設定として読み込めないことを確認した。再現には `cargo test --locked -p outbound-policy-inventory` を使う。

同じ `billing` 設定で各ケースを 1 回ずつ実行する。表の数値は **HTTP 送信件数 / 通常違反通知件数 / ガード拒否通知件数**。通常違反とガード拒否が重なる場合はガードを優先する。Enforce で DNS 前に通常拒否が確定したときはガード結果を推測しない。

| ID・条件 | Discovery | Report-only | Enforce |
| --- | --- | --- | --- |
| M01 明示 allow・公開先・接続成功 | 1 / 0 / 0 | 1 / 0 / 0 | 1 / 0 / 0 |
| M02 no_match・公開先・接続可能 | 1 / 0 / 0 | 1 / 1 / 0 | 0 / 1 / 0 |
| M03 明示 deny・公開先・接続可能 | 1 / 0 / 0 | 1 / 1 / 0 | 0 / 1 / 0 |
| M04 明示 allow・未承認内部 IP | 0 / 0 / 1 | 0 / 0 / 1 | 0 / 0 / 1 |
| M05 明示 allow・DNS 失敗 | 0 / 0 / 1 | 0 / 0 / 1 | 0 / 0 / 1 |

| ID | 追加の検証 | 期待値 |
| --- | --- | --- |
| E01 | 合成した識別文字列をヘッダー、本文、クエリ、パス、userinfo、機密ホスト、例外に入れる | ログ、エラー、デバッグ出力、JSON、候補の全てで識別文字列の出現ゼロ |
| E02 | ローカル出力先を失敗させる | 制御結果・送信回数は不変。欠損を明示し、候補の完全性を主張しない |
| E03 | 観測データの順序を入れ替え、二期間を比較する | 同じ期間の集計は同じ結果。新規・継続・今回未観測・版変更・比較不能を区別 |
| E04 | 拒否、結果不明、内部例外、パス不明を含む候補を生成する | 不適格な宛先は自動候補から除外。未確定候補は有効なポリシーとして読み込めない。元設定の変更ゼロ |

## 6. 合否を残す形式

実行記録に試験 ID、実行日、コミット、依存版・feature、OS と TLS バックエンド、設定版、モード、期待値、実測値、合否、機密除去後の証跡を含める。未実行・観測不能・非対応はそれぞれ区別する。コアの一致だけでアダプターを合格にしない。

## 7. CLI と言語連携

| ID | 手順 | 合格条件 |
|---|---|---|
| F01 | crates/cli/tests/cli.rs で設定、標準入力、診断、集約、比較、下書きを検査 | 全 6 操作と 0–4 の終了コードが一致。エラーに機密マーカーなし。候補は未承認 |
| F02 | scripts/test-node.sh で npm pack 後に空のディレクトリへオフライン導入し、名称が `@akito_tsukahara/outbound-policy` であることを確認 | CommonJS と ESM から利用可能。URL、請求通知、IP 条件の 45 件で CLI と Wasm の判定・理由・ルール ID が一致 |
| F03 | 同スクリプトから Node.js と PHP で固定ループバック宛てを指定 | enforce で address_forbidden と not_sent。本文マーカーなし。report_only の設定は初期化拒否。外部通信なし |

F03 は送信前の検査。実際の TLS 接続と応答は Rust クライアントの隔離試験が対象。言語連携経由での送達成功や性能は未測定。

## 8. IntelliJ IDEA の評価器確認

[IDE テスト](../../integrations/intellij/src/test/kotlin/dev/outboundpolicy/EvaluatorCheckTest.kt) と Rust CLI のテストで [同じ期待値](../../fixtures/billing-decisions.json) を使用する。

| ID | 手順 | 合格条件 |
|---|---|---|
| I01 | ZIP の対象が 263 ～ 263.* であることを照合し、IDEA 263 の ActionManager から登録 ID を取得し、Rust CLI で請求通知 2 件を一括評価 | アクションをロードできる。POST の explicit_allow とルール ID、GET の no_match と空のルール ID 一覧が一致 |
| I02 | CLI 未指定、相対パス、ファイル欠落、出力の一部欠落、異常な終了コードを再現 | すべて UNKNOWN。CLI のエラーや部分的な許可を表示しない |
| I03 | 応答しないテストプロセスを短い期限と明示的キャンセルで停止 | 待ち続けず UNKNOWN。実際の HTTP 送信なし |

## 9. IntelliJ の編集支援と診断

[IDE fixture](../../integrations/intellij/src/test/kotlin/dev/outboundpolicy/InspectionTest.kt) と [CLI テスト](../../crates/cli/tests/cli.rs) を実行する。

| ID | 入力 | 合格条件 |
|---|---|---|
| I04 | 設定の mode、ルールのキー、不正な Origin | 候補に既存キーを含めず、invalid_rule は対象ルールの先頭を指す |
| I05 | 同一ファイルの POST、GET、動的 URL、SDK 呼び出し | 該当位置に許可候補とルール ID、拒否候補と理由、UNKNOWN 2 件。生 URL は診断に含めない |
| I06 | 明示指定なし、設定欠落 | 指定なしは対象外。設定欠落時は UNKNOWN |
| I07 | 2 期間のイベント、同じ違反を含む後続期間、期間重複 | 新規・継続違反と未承認候補を区別。比較不能時は新規判定しない |
| I08 | JSON 配列、CLI の inventory 出力、不正な表示先と承認済みに変更した下書き | 正常な集計は同じ表示。不正入力は内容を表示せず拒否 |

macOS x86_64 上の IDEA 2026.1（261.22158.277）を runIde でヘッドレス起動し、検証専用の ApplicationStarter から登録アクション、設定エラーの位置、Java の 4 件の種別と行、保存済みイベントの新規違反・下書き表示用データを確認した。検証用の起動コードは ZIP に含まない。手動の画面操作は未検証。[利用ガイド](../intellij.md) に画面での再現手順を記載した。

## 10. リリース候補の共通試験

[実測条件と結果](release-candidate.md) · [再現手順](../development/release.md)

| ID | 入力と対象 | 合格条件 |
|---|---|---|
| R01 | [共通の 12 件](../../fixtures/conformance.json) を 3 モードで Rust、CLI、npm 導入後の Wasm、IDE のブリッジに入力 | 許可・拒否・保留・不正、理由、ルール ID が期待値と一致。診断に機密マーカーなし |
| R02 | [5 件の接続候補](../../fixtures/guard-regression.json) と G01–G14・M01–M05 の隔離試験 | 全モードで通常許可とガード遮断を区別。模擬送信の非出力試験と Linux の実接続試験を分ける |
| R03 | 固定シードで設定 JSON と URL を変異。通常 4,096 組、候補試験 100,000 組 | パニックなし。同一 URL を渡したアダプター評価と一致。許可には既知ルールが必要。空のアダプター URL では許可しない |
| R04 | 版・許諾・公開フラグ、CLI と Wasm のコア版、IDE ZIP、npm 導入、ハッシュ | 版や同梱物の不一致は失敗。公開操作なし |
| R05 | Rust、CLI、Node/Wasm の同一ワークロードと I02・I03 の障害・中断 | 測定条件と結果を記録。実行失敗・中断を許可と表示しない。共有 CI の実行時間に一律の閾値は設けない |

## 証跡と導入例の回帰試験

| ID | 入力 | 期待結果 |
|---|---|---|
| R06 | npm 導入後の単発 Webhook で同一・別 Origin と鍵なし・共通鍵・別鍵を検証 | 鍵なしは集計先不明。共通鍵では同じ Origin のみ合算。別鍵の混入は拒否 |
| R07 | 隔離環境の TCP 接続拒否、イベント v1・v2 の監査と IDE 比較 | HTTP 未送信、接続失敗 1、通常許可なら違反 0。禁止 IP は遮断として検出 |
| R08 | README 冒頭の JSON と観測用設定で同じ GET を模擬実行 | enforce は名前解決前に停止。report_only は違反を通知しガード通過後に送信 |
| R09 | 同じ診断記録器で片方の送信を保留し、もう一方を完了 | 連番と鍵付き別名の両方で宛先が一致し、記録失敗は 1 件 |
| R10 | [共通の子プロセス応答](../../fixtures/webhook-replies.json)、途中終了、過大出力、PHP の入力・終了待ち | HTTP 応答、未送信、送達不明を区別。期限超過で停止し再送なし |
| R11 | 同一メソッドの送信済み allow と送達不明 no_match | 下書きなし。候補の混入・合計不一致は拒否し、正しい集計は往復可能 |
| R12 | Enforce で IP 条件付き deny のみ、IP 条件付き allow、無条件 allow と IP 条件付き deny | resolver は順に 0、1、1 回 |
| R13 | 通常判定に通信・記録・未知の理由を入力し、記録失敗も直列化 | 不正な判定は拒否。記録失敗は audit_failed を維持 |
| R14 | 境界が接する期間、重複、逆順、同率の標本、異なる収集率を比較 | 時系列順で重複のない完全収集だけ違反を分類。探索用差分の可否を分け、CLI と IDE に理由を表示 |
| R15 | マーカー付き Java ファイルで Map.get / put、List.get と未解決の SDK 呼び出しを混在 | コレクション操作は対象外。未解決の候補は弱い UNKNOWN。HTTP の許可・拒否候補は維持 |
| R16 | 本体と `/webhook` を含む同じ npm 候補を Node.js 22・24 に新規導入。ESM・CommonJS と TypeScript の .mts・.cts を実行 | 配布物、Wasm・CLI・Webhook の版、共通判定が一致。JS と Wasm にローカルパスなし |
| R17 | Webhook で入力を読まない子と、応答後も終了しない子を Node.js・PHP から起動 | 期限で停止。送達不明として扱い、再送しない |
| R18 | IDEA で同一版の CLI、版情報の欠落・不一致、応答不正、停止、キャンセルを試す | 固定例と両方の版が一致したときだけ MATCH。診断・検査・レポートの応答確認を共通化 |
| R19 | CLI を一時鍵で署名したハッシュ一覧と照合して 2 箇所に配置し、絶対パスを切り替える | 実行権限と SHA-256 が一致。旧・新・旧の順で同じ版の IDE 問い合わせが成功 |
| R20 | [掲載用の ZIP 検査](../development/marketplace.md) と一時証明書での署名・検証 | ID、版、ベンダー名・サイト、製品 URL、任意依存、アイコン、説明、ライセンス、同梱例を確認。手動検証用の Java をコンパイルし、サンプルの期間比較を確認。署名前後で同じ JAR だけを含み、指定した IU-263 のビルドとプラグイン版の Verifier が Compatible |
| R21 | [コアの配布試験](../development/crates-io.md) で .crate を展開し、全ターゲット・文書試験、請求通知の例、新規利用側での README 例を実行 | 同梱一覧・許諾・共有入力が一致。Rust 1.88 で R01 の 12 件 × 3 モードが一致。実公開なし |
