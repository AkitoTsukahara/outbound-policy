# outbound-policy-core 0.1.0 の初回公開判断

[Issue #53](https://github.com/AkitoTsukahara/outbound-policy/issues/53) ｜ [検証対象](https://github.com/AkitoTsukahara/outbound-policy/commit/743911e24ae43f658362ee9cffeb26cad22705f4) ｜ [再現・承認・配布手順](../development/crates-io.md)

## 公開結果（2027-01-01 UTC）

[PR #57](https://github.com/AkitoTsukahara/outbound-policy/pull/57) の[マージコミット](https://github.com/AkitoTsukahara/outbound-policy/commit/8a62afce3b7b567995aca7641214718038f21ff9) から、承認済みの [outbound-policy-core 0.1.0](https://crates.io/crates/outbound-policy-core/0.1.0) を公開。所有者は [AkitoTsukahara](https://crates.io/users/AkitoTsukahara)。ほかの 6 crate は対象外。

- Cargo 1.101.0 で作成した最終版は、事前検証した 22 ファイルにコミット情報 `.cargo_vcs_info.json` だけを追加したもの。
- SHA-256 は `b5901c8e9e8f35f34b26907a6876be566c3c58d96bc739cfde64b94eb36d6451`。配布物を再取得し、公開直前のファイル、レジストリのチェックサム、利用側の Cargo.lock と照合した。
- 空の Cargo キャッシュと新規プロジェクトで `cargo add outbound-policy-core@=0.1.0` を実行。配布版 README の例で POST の許可と GET の拒否を確認。[docs.rs](https://docs.rs/outbound-policy-core/0.1.0/outbound_policy_core/) の API 文書も確認した。

## 承認前の検証

当時の状態を以下に記録する。GitHub の v0.1.0 とは別の配布候補。crate 単体でビルドできるように整備した後のコミットを使用した。全 7 crate が公開禁止のままで、今回の検証では登録・タグ作成を行っていない。

## 公開主体の確認（2027-01-01 UTC）

[crates.io の AkitoTsukahara](https://crates.io/users/AkitoTsukahara) はユーザー ID 455836。公開 API で [cookie-inspector-core](https://crates.io/api/v1/crates/cookie-inspector-core/owners) と [csp-inspector-core](https://crates.io/api/v1/crates/csp-inspector-core/owners) の所有者が同じアカウントであることを確認した。[候補名のインデックス](https://index.crates.io/ou/tb/outbound-policy-core) と所有者照会は HTTP 404 だった。

候補名の予約や商標上の利用可否は未確認。公開時に再照会し、対象地域での名称・商標、担当者と保守体制、実際のログイン・公開権限、認証手段を確定する。dry-run の成功だけでは権限を判定できない。

## 配布候補

| 項目 | 結果 |
|---|---|
| アーカイブ | `outbound-policy-core-0.1.0.crate`、15,339 バイト、22 ファイル |
| 環境 | macOS x86_64、Rust / Cargo 1.101.0。最低対応版は Rust 1.88 |
| SHA-256 | `517c2501c06d465d1e12d1b3cf9dd23dfc55a6e9c6b83f750962007f190a571e` |
| 配布対象 | 一時作業先の core だけで crates.io を許可。インデックス照会を含む dry-run は送信前に停止。オフライン梱包結果と同一 |
| 許諾 | MIT。ルートの LICENSE と同一の本文を同梱。依存コードやネイティブ実行ファイルを同梱しない |

Rust / Cargo 1.88.0 でも 22 ファイルの名前と内容はすべて同一だった。tar ヘッダーの更新時刻とその検査値に差があるため、圧縮ファイルの SHA-256 は版をまたいで比較しない。

同梱一覧は次のとおり。Cargo が正規化したマニフェストと元のマニフェストを両方含む。

- ルートに Cargo.toml、Cargo.toml.orig、Cargo.lock、README.md、LICENSE
- src に lib.rs、evaluate.rs、offline.rs、report.rs、target.rs
- examples に billing.rs、benchmark.rs
- fixtures に billing.json、billing-enforce.json、observations.jsonl、url-policy.json、urls.json、conformance.json
- tests に contracts.rs、evaluate.rs、mutation.rs、conformance.rs

## 依存と動作範囲

ロック済みの直接依存は ipnet、serde、serde_json、url。推移依存を含む 41 件のマニフェストと許諾ファイルの存在を確認した。MIT 選択可が 22 件、Unicode-3.0 が 18 件、MIT または Apache-2.0 に Unicode-3.0 が加わるものが 1 件。ICU の依存が Rust 1.88 を要求する。版とチェックサムは同梱の Cargo.lock を参照する。

ライブラリ本体は DNS、時計、HTTP、永続化、IDE を利用しない。IP アドレスは値として扱い、解決結果は呼び出し側が与える。計測用の時計は benchmark 例に限定する。判定結果は実際の送信結果とは区別する。

## 検証範囲

[試験 R21](verification.md) を Rust 1.88.0、1.101.0 で実施。展開後の試験 14 件と文書試験 1 件、API 文書生成、請求通知の POST 許可・GET 拒否、新しい利用側からの README 例が成功した。R01 は共有入力 12 件を 3 モードで照合した。CI で共有データや MIT 本文のずれ、同梱ファイルの過不足を拒否する。公開後の確認結果は冒頭に記載した。
