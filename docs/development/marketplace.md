# JetBrains Marketplace 提出前の確認

対象は IntelliJ IDEA 2026.3（263.*）、macOS と Linux の x86_64。Windows、arm64、他製品の対応は表明しない。確認済みのビルドと制限は[検証記録](../research/marketplace-0.1.0.md)に記載する。以下はローカルでの検証手順であり、CI からは提出しない。

## 掲載情報

- ID は `dev.outboundpolicy.idea`、表示名は Outbound Policy。[登録ベンダー](https://plugins.jetbrains.com/vendor/AkitoTsukahara) は AkitoTsukahara。ベンダーサイトは他製品と共有する [GitHub プロフィール](https://github.com/AkitoTsukahara)。プラグインのホームページは [outbound-policy](https://github.com/AkitoTsukahara/outbound-policy) を指定する。[plugin.xml](../../integrations/intellij/src/main/resources/META-INF/plugin.xml) と署名前後の ZIP で照合する。提出直前に権限、連絡先の受信可否と名称・商標を再確認する。
- 説明・変更履歴は plugin.xml、アイコンは [pluginIcon.svg](../../integrations/intellij/src/main/resources/META-INF/pluginIcon.svg)。[英語版の導入・プライバシー](../intellij.en.md)、[日本語ガイド](../intellij.md)、[MIT](../../LICENSE)、[一般窓口](https://github.com/AkitoTsukahara/outbound-policy/issues)、[セキュリティ報告](../../SECURITY.md)、[プライバシー方針](../../PRIVACY.md)、[サポート方針](../../SUPPORT.md) を照合する。報告の入口は Issues。審査中のZIPは変更せず、掲載情報が編集可能になった時点でリンクの反映を確認する。
- [入力欄](../images/idea-inputs.png)と[結果](../images/idea-comparison.png)は架空データで実際のパネルを描画した参考画像。既存ディレクトリの絶対パスを Gradle の test に `-PpreviewDir` で渡すと再生成できる。GUI での導入後、IDE の全体像も分かる画像を採取し、個人情報や実データがないことを[掲載ガイドライン](https://plugins.jetbrains.com/docs/marketplace/jetbrains-marketplace-approval-guidelines.html)に沿って確認する。

## 同じコミットで検証する

JDK 21、Rust stable、Python 3、OpenSSL 3、shasum を使用する。IDE は対象の実体（macOS はアプリの Contents）、SIGNER は JetBrains Marketplace ZIP Signer 0.1.45 の CLI JAR、VERIFIER は Plugin Verifier 1.411 の all.jar の絶対パスを環境変数に設定する。ツールは配布物に含めない。

```sh
scripts/check-idea-cli.sh
cli="$PWD/target/release/outbound-policy"
(cd integrations/intellij && ./gradlew -PlocalIdea="$IDE" -PpolicyCli="$cli" test buildPlugin)
python3 scripts/release.py ide
scripts/check-idea-signature.sh
(cd target/idea-test-signatures && shasum -a 256 -c SHA256SUMS)
scripts/verify-idea.sh target/idea-test-signatures/outbound-policy-idea-0.1.0-test-signed.zip
```

検証用スクリプトは一時鍵を生成し、終了時に削除する。テスト署名 ZIP と証明書は target/idea-test-signatures に残る。これらは提出不可。Verifier の結果は表示されたディレクトリで確認する。異なるビルドを対象に加える場合は[互換性検証](https://plugins.jetbrains.com/docs/intellij/verifying-plugin-compatibility.html)を繰り返す。

### CI の検証範囲（R20）

[CI スクリプト](../../scripts/check-marketplace-ci.sh) は Maven Central から JetBrains の [Marketplace ZIP Signer 0.1.45](https://github.com/JetBrains/marketplace-zip-signer) と [Plugin Verifier 1.411](https://github.com/JetBrains/intellij-plugin-verifier) を取得し、SHA-256 を照合する。ともに JetBrains、Apache-2.0、検証時のみ使用し再配布しない。版を変える際は取得先・ハッシュ・ライセンスを再確認する。

CI は一時鍵を使用し、署名前後の ZIP に同じ JAR だけが入っていることを確認する。Gradle が展開した IU-263.9005.84 で署名後の ZIP をオフライン検査する。SDK 更新時は対象ビルドと検証記録を同時に更新する。手元では IDE ごとに上の verify-idea.sh を同じ ZIP に対して繰り返す。判定ファイルは指定した IDE のビルド、プラグイン ID、版が一致し、Compatible の場合だけ合格とする。

## 手動検証用のプロジェクト

リポジトリのルートで `scripts/prepare-idea-sample.sh` を実行する。表示された新しい一時ディレクトリには架空のデータだけを配置する。CLI は外部の管理された場所に置き、対象の ZIP と同じリビジョンでビルドする。IDE を開く前にファイルの内容を確認する。

| 確認箇所 | 期待結果 |
| --- | --- |
| 新規プロファイルでプロジェクトを未信頼のまま開く | Java・設定の検査やレポート閲覧でプロジェクト入力を CLI に渡さない |
| 信頼後に JDK 21 を設定し src を Sources Root に指定 | インデックス完了後、Billing.java で POST が ALLOW 候補、GET が DENY 候補、変数が UNKNOWN。Map.put、Map.get、List.get に HTTP の指摘がない |
| src/outbound-policy.json | mode の値を補完できる。ルールを複製すると重複 ID が指摘される。確認後は変更を戻す |
| reports の 6 ファイルを開き Tools から比較 | Current に末尾 2、Previous に末尾 1 の設定・範囲・イベントを選ぶ。notify.example の POST が新規違反。結果は読み取り専用 |

CI は Java のコンパイル、設定の一致、CLI での比較を確認する。実機では [利用ガイド](../intellij.md) と照合し、OS・CPU・IDE ビルド・ZIP と CLI の SHA-256・項目別の結果を記録する。スクリーンショットにはユーザー名、ローカルパス、他のプロジェクトを含めない。

## 導入・切り戻し

1. 新規プロファイルの Install Plugin from Disk から対象 ZIP を導入し、[利用ガイド](../intellij.md)で同じコミットの CLI をビルドする。署名検証に失敗した配布物は実行しない。CLI の事前ビルド版を提供する場合は対象別にハッシュ一覧を署名し、別経路で確認した公開鍵で `openssl dgst -sha256 -verify release.pub -signature SHA256SUMS.sig SHA256SUMS`、続けて `shasum -a 256 -c SHA256SUMS` を実行する。
2. 絶対パス設定と自己診断を確認し、CLI 欠落、別版、停止とキャンセルで UNKNOWN を確認する。信頼前はプロジェクト入力を CLI へ渡さない。信頼後は補完、エラー位置、Java の HTTP 候補と通常の Map 操作、レポート比較、未承認候補を確認する。任意依存を無効にできる製品では各機能の有無も確認する。
3. 新版は別ディレクトリで検証する。問題があればプラグインを無効化し、旧 ZIP と対応する旧版 CLI の組を復元して再起動する。自己診断と共通例を再確認する。初版で旧版がなければ無効化を維持する。

## 承認後に行う作業

- [署名手順](https://plugins.jetbrains.com/docs/intellij/plugin-signing.html)に従い、提出用の秘密鍵と証明書チェーンは権限を限定した署名環境に保管する。提出権限と署名権限を分け、秘密鍵・パスフレーズ・提出トークンは Git、Issue、引数、ログに残さない。漏えい時は提出を止め、資格情報を失効・更新する。
- 署名環境で確定した ZIP に署名する。公開証明書を照合し、`java -jar "$SIGNER" verify -in "$SIGNED_ZIP" -cert "$CERTIFICATE"` で検証する。さらに `python3 scripts/release.py ide-signed "$UNSIGNED_ZIP" "$SIGNED_ZIP"` で内容を照合する。署名後の ZIP の SHA-256、コミット、CLI 版、Verifier の結果を記録し、この ZIP で導入試験を繰り返す。
- 初回は権限のあるベンダーが [Marketplace の手順](https://plugins.jetbrains.com/docs/intellij/publishing-plugin.html)で審査に提出する。公開範囲を確認し、必要なら [Make Hidden](https://plugins.jetbrains.com/docs/marketplace/hidden-plugin.html) を指定する。非表示でも審査を伴うため事前承認が必要。
- 承認後は配布ページの ID・ベンダー・対応ビルド・版を照合し、新規 IDE で Marketplace から再導入する。Marketplace の再署名を考慮し、提出物と配信物のハッシュを分けて記録する。障害時は追加提出を止め、[対象アップデートの管理](https://plugins.jetbrains.com/docs/marketplace/plugin-updates.html)から配布を停止し、必要に応じて Marketplace サポートに連絡する。影響版と回避策を案内し、新しい版で再検証する。

## Apple Silicon での CLI 起動確認（#48）

[実機の報告](https://github.com/AkitoTsukahara/outbound-policy/issues/48#issuecomment-8272389277)では CLI の静的署名検証後、起動時に終了値 137 となりファイルが消失した。原因は未確定。プラグインの証明書は macOS の CLI 署名には使えない。

- [再現ジョブ](../../.github/workflows/rc-macos.yml) は rc.1 の ZIP と CLI の SHA-256、隔離属性の有無、静的署名、版と固定入力への IDE 応答を検査する。ブラウザ取得後の M4 の挙動や GUI は別途確認する。
- 実機で削除や拒否が起きた場合は再試行せず、UTC 時刻と OS のセキュリティ通知、管理製品の判定を確認する。共有は判定の種類と OS 版等に限る。属性削除や保護機能の無効化は行わない。隔離属性の有無や終了値だけで原因を決めない。

### 2026.3 用の検証キット

[実機での非互換報告](https://github.com/AkitoTsukahara/outbound-policy/issues/48#issuecomment-8278652406) は 261.* が上限の rc.1 が対象。2026.3 では [#48 の手順](https://github.com/AkitoTsukahara/outbound-policy/issues/48) に従い v0.1.0 を使う。プラグインの版はどちらも 0.1.0 なので、外側のハッシュと内側のファイル名を照合する。

[rc.2 の M4 検証](https://github.com/AkitoTsukahara/outbound-policy/issues/48#issuecomment-8278984415) では rustc が消失した。原因未確定。警告を受けた端末では同梱ツールを再実行しない。プラグイン単体での導入、CLI 未設定時の UNKNOWN、固定語補完を先に確認できる。CLI が必要な操作は、管理下で導入済みの Rust を利用できる場合に限り、展開先で `/bin/bash build-offline.sh --toolchain /absolute/path/to/rust/bin` を使う。rustup のプロキシではなく rustc と cargo 本体のあるディレクトリを指定する。

再現ジョブの check-rc2 は公開済み rc.2 ZIP のハッシュ、内側のプラグイン ID と 263 ～ 263.* の指定を照合する。空の HOME とシステム標準の PATH からリポジトリの scripts/build-offline.sh を実行し、同梱 Rust（--bundled）と別途導入済みの Rust（--toolchain）でのビルド、版、固定入力への IDE 応答を確認する。ネットワークの物理的な切断、ブラウザ由来の隔離属性、IDE での証明書登録や GUI 操作は実機で確認する。

rustc の status はホスト名照合を含まないシェルの終了値。present は実行直後のファイル有無。失敗時は host=not-checked とし、起動成功後の host=mismatch と区別する。どれも拒否の原因を示すものではない。

### rc.1 のソースから個別に確認する場合

ネットワークの使える開発端末で次を実行する。rc.1 と同一コミットのソースとロック済み依存を target/offline-cli にまとめる。社内検証用に限定し、公開物に含めない。

```sh
scripts/prepare-offline-cli.sh a4d3765a45b4ff24193c66627b6161ebf1cb41fb
```

Apple Silicon 用 Rust、Cargo と Xcode Command Line Tools は端末管理者が承認した方法で事前に用意する。転送したアーカイブを信頼できる経路で控えた SHA-256 と照合してから、新しい作業ディレクトリで実行する。

```sh
src=outbound-policy-src-a4d3765a45b4ff24193c66627b6161ebf1cb41fb
tar -xzf "$src.tar.gz"
cd "$src"
CARGO_HOME=$(mktemp -d) cargo build --frozen --release -p outbound-policy-cli
target/release/outbound-policy --json --version
```

CLI と core が共に 0.1.0 なら、その絶対パスで #48 の IDE 試験を進める。結果には「ソースビルド」と記録し、配布版の起動確認は未完のまま残す。

### 次の事前ビルド版

承認済みの署名環境で APPLE_CLI_IDENTITY（Developer ID Application）と APPLE_TEAM_ID を指定し、クリーンな対象コミットで scripts/sign-macos-cli.sh を実行する。署名先は別ディレクトリ。Hardened Runtime とタイムスタンプを付け、署名の種別とチームを照合する。スクリプトは公証用 ZIP の作成までを行う。

[Apple の公証手順](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)に従う外部提出は承認後に行う。公証の成功、署名後のハッシュ一覧の再生成と署名、ブラウザから取得した最終キットの新規端末での起動、IDE 自己診断を確認するまで配布可とはしない。
