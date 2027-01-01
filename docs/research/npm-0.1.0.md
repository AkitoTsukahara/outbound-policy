# npm 0.1.0 の公開判断

[Issue #29](https://github.com/AkitoTsukahara/outbound-policy/issues/29) ｜ [初回検証のコミット](https://github.com/AkitoTsukahara/outbound-policy/commit/0a7e61148d51b696da550bd9156dd607315d780b) ｜ [再現・配布・非推奨化手順](../development/npm.md)

## 公開結果（2027-01-01 UTC）

[PR #57](https://github.com/AkitoTsukahara/outbound-policy/pull/57) の[マージコミット](https://github.com/AkitoTsukahara/outbound-policy/commit/8a62afce3b7b567995aca7641214718038f21ff9) から、承認済みの [@akito_tsukahara/outbound-policy@0.1.0](https://www.npmjs.com/package/@akito_tsukahara/outbound-policy/v/0.1.0) を public で公開。latest は 0.1.0。

- 承認前の同一スコープの候補との差分は package.json の公開設定のみ。Wasm を含む残り 11 ファイルは同一。
- SHA-256 は `54d2ad001189c18bc7b02fd803c8f3b864c5b7f354e2ece07425aff816db1022`。[Linux CI](https://github.com/AkitoTsukahara/outbound-policy/actions/runs/53152083434/job/164593340616) と macOS で一致。公開後に npm pack で再取得し、候補とのバイト単位の一致と dist.integrity を確認。
- 新規プロジェクトで npm install を実行し、ESM の POST 許可と CommonJS の GET 拒否を確認。再取得した tgz で Node.js 22.24.0 と 24.2.0、TypeScript 5.9.3 の .mts と .cts を試験し、両環境で 45 件の判定が Rust と一致した。

## 承認前の検証

当時の状態を以下に記録する。技術試験は成功。公開主体と名称の最終確認が済むまで private を維持する。今回の候補に対して実際の公開、スコープ作成、タグ付けは行っていない。

## 承認前の候補（private）

Cookie Inspector、CSP Inspector と同じスコープの `@akito_tsukahara/outbound-policy@0.1.0` を使用する。旧候補は未公開。新旧の全 12 ファイルを比較し、変更は package.json と README 内のパッケージ名だけで、Wasm と実行コード、型、許諾文は一致した。

- `akito_tsukahara-outbound-policy-0.1.0.tgz` は 274,269 バイト、展開後 3,384,149 バイト。
- SHA-256 は `1083f9e86c1ad952d89c012c15652abd12fd5f1d96ebb6d9584861e8a0fe6281`。
- オフライン dry-run の integrity は `sha512-t6v5QbpKin5BvciJ70aY2EHIwpLnkmQp9PQSThr2iIPfd1h5U4MU7QPM7HOPiEZ8hoPfE3K9E8w+gz9rGHWZ8Q==`。ファイルからの再計算と一致。

## 旧スコープの再検証（PR #51）

以前のローカル候補（下表）と CI の tgz（SHA-256 先頭 69114e8b）は異なっていた。ローカルで Rust 1.101.0 を 1.100.1 に変えると Wasm、標準ライブラリの帰属一覧、第三者許諾の 3 点が変化した。Rust 1.101.0 に統一すると macOS と Linux の差は Wasm だけに絞れた。wasm-bindgen 0.2.131 の --remove-name-section を指定すると両環境で同じ tgz になった。旧ローカル版との Wasm セクション比較でも変更は name のみ。

- 当時の tgz は 274,263 バイト、展開後 3,384,094 バイト。SHA-256 は `d070c0e94c7795f2ab98c8c4d621766e11edcff96c0e802e34b809a28bdcb14c`。
- オフライン dry-run の integrity は `sha512-lwW61gcQa4+LcjNxqLMOOZju2FDgI7BENbnKe4mCjz5bB5nljuVWWw1Rr0voR1J4SXkzDRWUTyIqC33KEH/63g==`。ファイルからの再計算と一致。
- [PR #51](https://github.com/AkitoTsukahara/outbound-policy/pull/51) で検証。承認後に private を外すと内容が変わるため、この値は公開版に流用しない。

## 旧候補と試験結果（0a7e611）

| 項目 | 結果 |
|---|---|
| 対象 | `@outbound-policy/core@0.1.0`、`outbound-policy-core-0.1.0.tgz`、282,544 バイト、展開後 3,443,445 バイト |
| SHA-256 | `42f7d260703a1b6dc7160433378b2cd52a9e8bb31456a1a66d883d17ac9f635f` |
| npm integrity | `sha512-cELTQcD8P8jS6XHlBzNX4WElV/jcHNZDFUlJBQ7bwcgyX/e2vx0VV1TyhEIscbVBfzlOkSs9adU1udqHsK/9mQ==` |
| ビルド | macOS x86_64、rustc 1.101.0、wasm-bindgen 0.2.131。版照合、fmt、Clippy、通常の Rust テスト 51 件成功 |
| 導入 | Node.js 22.24.0 と 24.2.0、npm 11.3.0。同じ tgz を各回空のディレクトリにオフライン導入。TypeScript 5.9.3 の strict・NodeNext で .mts と .cts をコンパイルし、ESM と CommonJS の両方を実行 |
| 判定 | CLI と Wasm の 45 入力、および共通 12 入力 × 3 モードを照合。README の enforce では禁止 GET を名前解決前に停止し、report_only では違反を通知して模擬送信 |
| Webhook | 送信用バイナリとコアは 0.1.0、応答版 1。鍵なしと共通鍵での複数プロセス集計、TCP 障害と違反の区別を確認。Node.js と PHP 8.5.7 で矛盾・途中終了・過大出力・入力待ち・終了待ちを検証。外部宛ての実送信なし |
| dry-run | 対象 tgz に対し npm publish の --dry-run --offline --ignore-scripts --access public --json で終了 0。未ログイン警告あり。前後で SHA-256 が一致し、integrity もファイルから再計算して一致 |

## 配布物の点検

- package.json、README、NOTICES、JS と型定義各 2 点、生成 JS、Wasm、MIT 本文、第三者許諾、Rust 標準ライブラリ帰属一覧の計 12 点。npm 実行時依存、インストールスクリプト、ネイティブ実行ファイルなし。追加・欠落・内容変更・リンクへの置換を試し、すべて検査で拒否した。Wasm に残っていたローカルのビルドパスは置換した。
- Cargo.lock に基づく通常・ビルド依存 48 件のうち MIT を選択可能なものが 29 件、Unicode-3.0 が 18 件、MIT または Apache-2.0 に Unicode-3.0 が加わるものが 1 件。ICU4X データと unicode-ident の Unicode 許諾、生成 JS の wasm-bindgen 帰属を確認した。対象クレート内の下位ディレクトリには LICENSE、LICENCE、NOTICE、COPYING で始まる追加ファイルは見つからなかった。
- 標準ライブラリの帰属一覧と許諾文を追加した。検査は対象版の配布物に限る。別置きのネイティブ版を配布する場合はそちらの同梱物を別途確認する。

## 承認前に残っていた確認

旧スコープに対する照会結果は新しい候補の権限確認には使えない。名称の利用可否と商標、公開主体、スコープ所有者、公開権限、担当メンテナーと認証方式は未確定。公開用設定を反映した候補は別のハッシュになるため、承認後に再検証する。
