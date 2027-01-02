# リリース候補の検証と公開判断

[候補の記録](../research/release-candidate.md) を更新してから公開可否を判断する。CI の権限はリポジトリの読み取りに限定する。PR のマージや候補作成ではタグ付け、署名、アップロード、公開を行わない。

## 配布単位

| 対象 | 候補に含めるもの | 公開条件 |
|---|---|---|
| npm | `@akito_tsukahara/outbound-policy`。同一版の Rust コアを含む Wasm、JS、型、MIT と帰属。Webhook は別置きの実行ファイルが必要 | スコープの所有・公開権限、名称、README、同梱物と Node 22 以降での導入を確認。npm 公開レジストリに限定 |
| CLI | OS・CPU 別の tar.gz に Rust コアをリンクした評価 CLI と Webhook、PHP ラッパー、ライセンス、報告手順を収録 | 各機種で実行・権限・署名・配布先を検証。GitHub Releases を候補とし、SHA-256 と対象環境を併記 |
| IntelliJ IDEA | `dev.outboundpolicy.idea` の ZIP に JVM クラス、固定例、MIT を同梱。CLI は別の同一版を絶対パスで指定する。IDE 内から自動取得しない | [Marketplace の提出手順](marketplace.md) で ID・表示名・ベンダー権限・説明・署名を確認。Plugin Verifier と実際の対象 IDE で ZIP 導入、権限、キャンセル、互換性を確認 |
| [crates.io](crates-io.md) | 初回は `outbound-policy-core` のみ（[#53](https://github.com/AkitoTsukahara/outbound-policy/issues/53)） | 名称・権限、README、許諾、展開した .crate 単体での試験と導入を確認。ほかの 6 crate は publish = false を維持 |

Rust、npm、Gradle は当面同じバージョンにそろえる。スキーマ版と利用者の policy_version は別管理。バージョン変更時は検査対象のマニフェスト、導入例と期待するファイル名をまとめて更新する。自己診断の成功だけでは全 API の互換性は保証されない。

npm は [初回公開の確認手順](npm.md) に従い、同じ tgz を Node.js 22 と 24 で検証する。検証用の TypeScript 5.9.3 は PATH 上の tsc または環境変数 TSC で指定する。

## 再現と梱包

クリーンな対象コミットで [Rust の手順](README.md)、[Node の準備](../integrations.md)、[IDE の準備](intellij.md) を確認する。Python 3.9 以降、Git、Unix 上の PHP 8 以降も必要。依存の取得後に試験を行う。

```sh
python3 scripts/release.py
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
MUTATION_ROUNDS=100000 cargo test --locked --release -p outbound-policy-core --test mutation -- --nocapture
scripts/test-node.sh
scripts/benchmark.sh
cargo build --locked -p outbound-policy-cli
cli="$PWD/target/debug/outbound-policy"
(cd integrations/intellij && ./gradlew -PpolicyCli="$cli" test buildPlugin)
python3 scripts/release.py ide
python3 scripts/release.py bundle
```

- Linux ではさらに [隔離条件](connection-guard.md) の下で `scripts/test-isolated.sh` を実行する。3 件の対象試験の存在を検査し、既定経路のないネットワーク名前空間で実接続する。通常テストでスキップされた結果を合格に含めない。
- bundle は現在のホスト向けに Rust と Wasm をビルドし、先に作成した IDE ZIP を検査する。別コミットで作った ZIP は流用しない。出力は `target/candidates/<版>-<コミット>-<ターゲット>/`。既存の候補は上書きしない。出力先で `shasum -a 256 -c SHA256SUMS` を実行する。ハッシュは改変検出用で、発行者の証明には署名が必要。
- ネイティブ版を空のディレクトリに展開し、`outbound-policy --version --json` で CLI と core の版を確認する。npm は候補の tgz を空のディレクトリにオフライン導入し、[共通例](../../fixtures/conformance.json) を照合する。IDE の導入と確認は[利用ガイド](../intellij.md)に従う。
- Rust 依存は Cargo.lock と対象別の cargo tree を使い、通常・ビルド依存のライセンス表記とトップレベルの許諾文・NOTICE を THIRD_PARTY.txt に収録する。生成物に含まれる C/C++、データ、コード生成物、ツールチェーン、ネストした帰属文の確認は別途必要。実際の配布構成から不要な記載と不足を確認する。

## 公開を承認した後の手順

1. 担当者が対象チャネル、版、対象コミット、許諾・帰属、名称、公開権限、セキュリティ報告窓口（Issues）、未検証範囲を記録する。資格情報は保護された公開環境だけで扱う。PR には渡さない。
2. 必要な公開フラグ変更は別 PR とし、変更後のコミットで全試験、梱包、署名とハッシュ照合をやり直す。検証済みコミットに版タグを付け、変更内容・制限・移行方法を用意する。
3. 承認済みの配布先だけで実施する。crates.io は #53 の検証を終えた core のみを対象にする。CLI を対象別に配布し、npm は対象の tgz で dry-run と内容の照合後に承認済みのスコープで公開する。IDE は署名済み ZIP を承認済みベンダーから提出する。各チャネルの配布物を新規環境で取得し、版・ハッシュ・共有例を再確認する。
4. 異常時は後続の公開を停止する。配布ページに影響範囲と直前の検証済み版を記載し、npm の問題版は非推奨にする。IDE は配布停止を依頼する。同じ版の差し替えを避け、修正版を新しい番号で検証する。機密性の高い報告は [SECURITY.md](../../SECURITY.md) に従う。

## CLI と Webhook だけを検証する

クリーンなコミットで Rust stable、Python 3.9 以上、Git、shasum を用意し、ルートで次を実行する。Node.js、JDK、IDE は不要。

```sh
python3 scripts/release.py native-bundle
```

出力は `target/native-candidates/<版>-<コミット>-<ホスト>/`。別の候補を上書きしない。同じコミットで再試験するときは空の CARGO_TARGET_DIR を指定する。対象ホストでビルドし、空のディレクトリに展開して両実行ファイルの版、公開例の判定、IDE プロトコル、Webhook の送信前拒否を確認する。接続試験は Linux の隔離ジョブで別に行う。

PR と main の CI は Linux x86_64 と macOS arm64 でホストを照合し、ハッシュをログに残す。macOS x86_64 はローカルで同じ手順を使う。CI の一時ファイルは配布しない。arm64 の検証対象はネイティブ実行ファイルに限る。正式な配布には別途署名・帰属の確認が必要。
