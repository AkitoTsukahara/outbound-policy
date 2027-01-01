# npm 初回公開の確認手順

[Issue #29](https://github.com/AkitoTsukahara/outbound-policy/issues/29) の候補は `@akito_tsukahara/outbound-policy`。オフライン評価と、別途ビルドした同版の実行ファイルを呼び出す Webhook を提供する。設定例と実行ファイルの照合方法は[利用ガイド](../integrations.md)を参照。

## 公開判断

- 承認までは `private: true` を保つ。公開レジストリでの 404 や GitHub の所有者名から [npm のスコープ](https://docs.npmjs.com/about-scopes/) の所有権を判断しない。
- 公開主体と対象地域を確定し、名称・商標の衝突を確認する。npm の管理画面でスコープ所有者、公開担当者の権限、保守と緊急対応を担当するアカウントを照合する。記録にトークンや認証コードを含めない。
- 初回は権限を確認した担当者による対話認証と二要素認証を候補にする。継続配布の [Trusted Publishing](https://docs.npmjs.com/trusted-publishers/) は別途設定と検証が必要。CI は読み取りと試験だけを行う。
- 承認後の変更案は package.json の private を外し、`"publishConfig": {"access": "public", "registry": "https://registry.npmjs.org/"}` を追加する。scripts/release.py の公開フラグ検査を承認した名称・版・配布先に限定して更新する。変更後は tgz が変わるため、全検証とハッシュの採取をやり直す。

## 再現性の確認

[指定版](../../scripts/npm-rust-version)の Rust と rust-docs を使う。Wasm の name セクションは配布物から除く。scripts/test-node.sh は全 12 ファイルの SHA-256 を表示し、tgz が[検証済み候補](../../scripts/npm-candidate.sha256)と違えば導入前に停止する。

意図した変更でも、まず既存の値で試験して差分を確認する。各ファイルのハッシュと版、許諾を確認し、内容が同じなら梱包条件も調べる。クリーンな環境で再現してから SHA-256 ファイルの 1 行と[検証記録](../research/npm-0.1.0.md)を更新し、全試験と CI で照合する。CI では期待値を自動更新しない。

## 同一の tgz を二つの Node.js で試す

[ビルド環境](../integrations.md)に加え、PHP 8 以降と検証用 TypeScript を用意する。クリーンなコミットで Rust の通常試験を実行し、Node.js 22 で次を実行する。インストールする TypeScript は検証専用で配布物には含めない。

```sh
npm install --prefix "$PWD/target/consumer" --ignore-scripts --no-audit --no-fund typescript@5.9.3
export TSC="$PWD/target/consumer/node_modules/.bin/tsc"
scripts/test-node.sh
archive="$PWD/target/npm/akito_tsukahara-outbound-policy-0.1.0.tgz"
shasum -a 256 "$archive" > target/npm/SHA256SUMS
```

同じ作業ツリーのまま Node.js 24 に切り替える。次の試験は再梱包しない。

```sh
shasum -a 256 -c target/npm/SHA256SUMS
scripts/test-node.sh "$archive"
npm publish "$archive" --dry-run --offline --ignore-scripts --access public --json > target/npm/dry-run.json
shasum -a 256 -c target/npm/SHA256SUMS
```

両方で全エントリの名前・種類と元ファイルのバイト列を照合し、空のディレクトリにオフライン導入する。型定義は NodeNext の .mts と .cts でコンパイル後に実行する。CLI、コア、送信用バイナリの版、判定、Webhook の異常応答を検証する。[dry-run](https://docs.npmjs.com/cli/v11/commands/npm-publish/) の結果では名称、版、ファイル、サイズ、integrity を確認する。認証と権限の確認は別途必要。

## 同梱物と許諾

- MIT 本文を dist/LICENSE、生成 JS の帰属を NOTICES.txt に含める。wasm-bindgen の版を更新する際は [上流の許諾文](https://github.com/wasm-bindgen/wasm-bindgen/blob/0.2.131/LICENSE-MIT) と生成コードを再点検する。
- Cargo.lock から Wasm 向けの通常・ビルド依存を列挙し、ライセンスと通知を dist/THIRD_PARTY.txt に収録する。ICU4X のデータと unicode-ident の [Unicode License v3](https://www.unicode.org/license.txt) も確認する。新しいライセンス表記が出たら内容を確認してから許可リストを更新する。
- rust-docs から同じツールチェーンの標準ライブラリ帰属一覧と許諾文を同梱する。依存更新時はソース内の個別表記・生成データ・入れ子の許諾文も調べる。自動検査だけで再配布の可否は確定しない。

## 配布後の確認と問題版の扱い

公開後に `npm view @akito_tsukahara/outbound-policy@0.1.0 dist.integrity dist.tarball` で確認し、空の作業先で `npm pack @akito_tsukahara/outbound-policy@0.1.0 --ignore-scripts` したファイルを承認済みハッシュと照合する。対象コミットで取得した tgz の絶対パスを scripts/test-node.sh に渡して再検証する。

不一致や障害時は後続の公開を停止し、影響範囲と回避策を確認する。権限を持つ担当者が [npm deprecate](https://docs.npmjs.com/cli/v11/commands/npm-deprecate/) で対象版だけに案内を付ける。例は `npm deprecate '@akito_tsukahara/outbound-policy@0.1.0' 'Do not use this release. See the project advisory.'`。同じ版を差し替えず、修正版を新しい版で再検証する。
