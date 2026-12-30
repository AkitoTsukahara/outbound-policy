# HTTPS アダプターの接続契約

[通常評価](../../crates/core/src/evaluate.rs) と [接続ガード](../../crates/guard/src/lib.rs) は I/O を行わない。以下の手順を守るアダプターと組み合わせて使う。[公開 HTTPS クライアント](../../crates/https/src/lib.rs) はこの手順を実装する。[試験用 GET クライアント](../../crates/guard/tests/isolated.rs) は故障注入に使う。

## 処理順の選択

| 方式 | 解決と送信の順序 | 採否の理由 |
| --- | --- | --- |
| http-acl-reqwest | middleware で要求を検査し resolver で候補を絞る。redirect は別設定 | 混在候補の全件拒否と送信前の peer 照合を追加する必要がある |
| Laravel 系の IP 固定 | 事前に解決・分類し、元のホスト名を維持して接続 IP を指定する | 名前と接続 IP を分ける設計を採用する |
| reqwest の応答から検査 | 応答後に remote_addr を取得 | HTTP 送信前に停止できない。#9 の採用条件を満たさない |
| 隔離試験 | 全候補を審査し、数値アドレスに TCP 接続、peer 照合、TLS、送信直前の再検査、HTTP の順に実行 | 各段階の失敗を分けて測定できる。下記の専用クライアントで採用 |

参照先は [OSS 比較](../research/oss-comparison.md) と [設計判断 D1〜D5](../../THREAT_MODEL.md) に記載した。

## #9 の選定結果

[reqwest 0.13.6 の connector_layer](https://docs.rs/reqwest/0.13.6/reqwest/struct.ClientBuilder.html#method.connector_layer) は既存コネクターをラップする。[Response::remote_addr](https://docs.rs/reqwest/0.13.6/reqwest/struct.Response.html#method.remote_addr) と [reqwest-middleware](https://docs.rs/reqwest-middleware/latest/reqwest_middleware/trait.Middleware.html) の要求・応答境界では、今回必要な TCP 接続直後の peer 照合と送信直前の再審査を実証できなかった。代わりに [Hyper の HTTP/1.1 handshake](https://docs.rs/hyper/1.13.1/hyper/client/conn/http1/fn.handshake.html) に、照合済みの TLS ストリームだけを渡す。http-acl-reqwest からは要求の検査と名前解決の分離を参考にした。依存、ソース、テストの転用はない。

- 管理者が指定した再帰 DNS サーバーに TCP 接続し、1 接続内で絶対名の A と AAAA を取得する。応答 ID、質問、クラス、種別、切断フラグ、応答コードを検査する。CNAME は各応答内で順番に完結する最大 16 段の同一チェーンに限定する。片系が空なら終端を含むゾーンの SOA を要求する。キャッシュ、検索サフィックス、DNS の代替経路は使わない。
- WebPKI のルートと管理者が明示した DER 証明書を信頼する。ALPN は http/1.1 のみ。TLS セッション再開と早期データは使わない。HTTP リクエストは origin-form に限定し、Host は正規化した authority から生成する。Authorization を設定する場合は要求ごとに対応する正規化 HTTPS Origin を指定する。
- 1 要求の DNS 開始から応答本文の読取まで同じ期限を使う。同期の診断コールバックは期限の対象外。Guard は Client が所有し、実行中に設定を差し替えない。別の Client を生成しても旧インスタンスを自動では失効させない。緊急の失効にはアプリ側の処理停止や実行環境での出口制御も必要になる。

## 呼び出し側の責務

1. 管理者が HTTPS 直結を認めた環境だけで、検証済み設定と別管理の組織設定を `Guard::new` に渡す。環境 proxy が必要、または経路が不明な場合は `Route::Unsupported` とする。ガード自身は OS の設定を検出しない。呼び出し元に resolver、Host、接続プール、自動リトライ、他プロトコルを変更させない。
2. `Guard::plan` にクライアント ID、メソッド、元の URL、送信側で解析した URL を渡す。resolver は末尾ドット付きの絶対名で A と AAAA の両方を調べる。空の片系を許すのは正規 NODATA の場合だけ。CNAME の終端を含む完全な結果を返せなければ `Answer::Incomplete` とする。IP リテラルでは resolver を呼ばない。
3. 通常ルールの条件とガードの全候補審査を通過したら、A、AAAA 順の先頭候補と実効ポートを `Plan::peer()` から得る。直ちにその数値アドレスへ一度だけ接続し、実ソケットの peer を `Plan::connected` に渡す。再解決、並列接続、別候補への切替は行わない。
4. TLS は元の名前で証明書と信頼チェーンを検証する。IP リテラルでは IP 識別子を照合する。TLS 早期データは使わない。認可した URL・メソッドと送信内容を固定し、Host は元の authority から生成する。最新の Guard と UTC 秒を `Connected::before_send` に渡し、設定インスタンスの変更や例外失効があれば HTTP を送らず切断する。更新時には必ず Guard を新しく作る。
5. 応答後は接続を破棄する。3xx はそのまま返し、Location を自動で開かない。明示的に次の hop を要求する場合も手順 2 から始める。認証情報、Cookie、本文、以前の接続許可を引き継がない。送信後の切断は delivery_unknown とする。

## 宛先と例外

- [分類表](../../crates/guard/src/address.rs) は 2026-12-30 に照合した IANA の [IPv4](https://www.iana.org/assignments/iana-ipv4-special-registry/iana-ipv4-special-registry.xhtml)・[IPv6](https://www.iana.org/assignments/iana-ipv6-special-registry/iana-ipv6-special-registry.xhtml) を基にする。特殊用途ブロック内の個別の到達可能な割当も一括拒否する。IPv6 は ULA 以外では 2000::/3 内だけを公開候補とし、射影アドレスは IPv4 に戻す。Public は実際の経路や所有者を保証しない。
- 組織の保護 IP と正規化済み DNS 名の完全一致は例外に優先する。組織独自の内部経路・管理サービス・変換用プレフィックスは管理者が登録する。既知の metadata 名やアドレスの組み込みリストは網羅的ではない。
- 内部例外の各 CIDR は RFC 1918、ULA または組織指定範囲の内側に限定する。環境、クライアント、正規化済み HTTPS Origin、全候補を単一例外で満たし、通常評価も allow の場合だけ使える。所有者と承認者は異なる識別子とし、承認の真正性は管理側で保証する。複数該当時は期限内の ID 昇順で先頭を使用する。

## 依存関係

通常依存の url と ipnet はコアと共有する。テスト専用に rustls 0.23.49（Apache-2.0 OR ISC OR MIT、std と ring）、rcgen 0.14.12（MIT OR Apache-2.0）、間接依存 ring 0.17.14（Apache-2.0 AND ISC）を Cargo.lock に固定した。試験中に証明書を生成し、鍵や第三者の実装は同梱しない。ring の旧プロバイダーは隔離試験だけで使う。

専用クライアントの採用版は Cargo.lock、機能指定は [Cargo.toml](../../crates/https/Cargo.toml) を参照する。追加の Rust 依存は Tokio 1.55.1、Hyper 1.13.1、hyper-util 0.1.23、http-body-util 0.1.5（MIT）、tokio-rustls 0.26.6 と hickory-proto 0.26.4（MIT OR Apache-2.0）、webpki-roots 1.0.12（CDLA-Permissive-2.0）。TLS は rustls 0.23.49 と aws-lc-rs 1.20.0 を使用する。配布前にルート証明書、aws-lc-sys のネイティブ依存を含む同梱条件と表示を再確認する。
