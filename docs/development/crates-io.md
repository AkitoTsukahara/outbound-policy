# outbound-policy-core の初回公開手順

[Issue #53](https://github.com/AkitoTsukahara/outbound-policy/issues/53) ｜ [0.1.0 の検証記録](../research/crates-io-0.1.0.md) ｜ [配布方針](release.md)

対象は `outbound-policy-core` だけ。承認までは全 7 crate で `publish = false` を維持する。CI はオフライン梱包と利用側の試験のみを実行する。GitHub Releases の承認は crates.io に適用しない。

## 承認前の試験 R21

クリーンなチェックアウトで [Rust の通常試験](README.md) を実行する。Python 3.9 以降と Rust stable、最小対応版の Rust 1.88.0 を用意する。以下はリポジトリのルートで実行する。

```sh
cargo fetch --locked
rustup toolchain install 1.88.0 --profile minimal
RUSTUP_TOOLCHAIN=1.88.0 CARGO_TARGET_DIR=target/msrv python3 scripts/test-core-package.py
python3 scripts/test-core-package.py --registry-dry-run
(cd target/core-candidates && shasum -a 256 -c SHA256SUMS)
```

- [検査スクリプト](../../scripts/test-core-package.py) は MIT 本文と共有入力のコピーを照合し、一時ディレクトリの core だけを `publish = ["crates-io"]` にする。workspace のロックから不要な依存を除き、梱包したファイルの一覧・種類・内容を検査する。
- 取り出した .crate だけで全ターゲット、文書試験、API 文書生成、請求通知の例を検証する。別の新規プロジェクトでは README の Rust コードを実行する。これはローカルのパス依存を使う試験。公開後のレジストリからの導入は別途確認する。
- 通常は Cargo のキャッシュだけを使う。`--registry-dry-run` 指定時のみ crates.io のインデックスに接続し、[cargo publish --dry-run](https://doc.rust-lang.org/cargo/commands/cargo-publish.html) で生成された .crate と梱包候補がバイト単位で一致することを確認する。アップロードしない。ツールチェーンの違いで生成マニフェストや圧縮結果が変わり得るため、ハッシュには Cargo の版を併記する。
- 共有サンプルや LICENSE の変更時は crates/core 内の対応ファイルも更新する。追加ファイルは Cargo.toml の include とスクリプトの許可一覧を併せて確認する。

## 承認時に確定する項目

対象版、コミット、ハッシュ、名称と対象地域の商標確認、公開担当者、保守・緊急対応担当を記録する。初回の候補は [AkitoTsukahara](https://crates.io/users/AkitoTsukahara)。本人がログイン状態と権限を確認し、初回は対象名の新規公開に必要な権限だけを持つ短期トークンを使う。認証情報は CI、リポジトリ、コマンド履歴、ログに残さない。継続配布での [Trusted Publishing](https://crates.io/docs/trusted-publishing) は別途設定・検証する。

## 承認後のみ

1. 別 PR で対象の core だけを crates.io に限定して公開可能にする。scripts/release.py と scripts/test-core-package.py の検査も、承認済みの名称・版・レジストリに限定して変更する。残り 6 crate の禁止設定は維持する。
2. マージ後のクリーンなコミットで通常試験、R21、`cargo publish --dry-run --locked --registry crates-io -p outbound-policy-core` を実施する。リポジトリから直接作る候補には VCS 情報が加わり得る。承認前のハッシュを流用せず、差分と最終 SHA-256 を確認し、認められていない差があれば停止する。
3. 公開担当者が対象コミットと版を再確認し、同じ作業先で `cargo publish --locked --registry crates-io -p outbound-policy-core` を一度だけ実行する。結果が不明なら再実行前に登録状態を確認する。
4. 空の利用側プロジェクトで `cargo add outbound-policy-core@=0.1.0` を実行し、README の例を再現する。レジストリのチェックサム、[docs.rs](https://docs.rs/outbound-policy-core/0.1.0/)、`cargo owner --list outbound-policy-core` を照合する。初回公開済みの版は差し替えない。
5. 問題時は後続配布を停止し、影響と移行方法を案内する。必要に応じて権限のある担当者が `cargo yank --version 0.1.0 outbound-policy-core` を実施し、修正版を新しい版で検証する。[yank](https://doc.rust-lang.org/cargo/commands/cargo-yank.html) 後も既存のロック済み利用者には更新案内が必要。
