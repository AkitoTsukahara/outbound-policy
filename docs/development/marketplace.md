# JetBrains Marketplace 提出前の確認

対象は IntelliJ IDEA 2026.1（261.*）、macOS と Linux の x86_64。Windows、arm64、他製品の対応は表明しない。確認済みのビルドと制限は[検証記録](../research/marketplace-0.1.0.md)に記載する。以下はローカルでの検証手順であり、CI からは提出しない。

## 掲載情報

- ID は `dev.outboundpolicy.idea`、表示名は Outbound Policy。ベンダー表示は仮。組織の管理者が所有者、提出権限、商標と名称、問い合わせ窓口を確認してから [plugin.xml](../../integrations/intellij/src/main/resources/META-INF/plugin.xml) に確定した表示を反映する。
- 説明・変更履歴は plugin.xml、アイコンは [pluginIcon.svg](../../integrations/intellij/src/main/resources/META-INF/pluginIcon.svg)。[利用手順・プライバシー](../intellij.md)、[MIT](../../LICENSE)、[一般窓口](https://github.com/AkitoTsukahara/outbound-policy/issues)、[非公開報告](../../SECURITY.md) を照合する。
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

## 導入・切り戻し

1. 新規プロファイルの Install Plugin from Disk から対象 ZIP を導入し、[利用ガイド](../intellij.md)で同じコミットの CLI をビルドする。署名検証に失敗した配布物は実行しない。CLI の事前ビルド版を提供する場合は対象別にハッシュ一覧を署名し、別経路で確認した公開鍵で `openssl dgst -sha256 -verify release.pub -signature SHA256SUMS.sig SHA256SUMS`、続けて `shasum -a 256 -c SHA256SUMS` を実行する。
2. 絶対パス設定と自己診断を確認し、CLI 欠落、別版、停止とキャンセルで UNKNOWN を確認する。信頼前はプロジェクト入力を CLI へ渡さない。信頼後は補完、エラー位置、Java の HTTP 候補と通常の Map 操作、レポート比較、未承認候補を確認する。任意依存を無効にできる製品では各機能の有無も確認する。
3. 新版は別ディレクトリで検証する。問題があればプラグインを無効化し、旧 ZIP と対応する旧版 CLI の組を復元して再起動する。自己診断と共通例を再確認する。初版で旧版がなければ無効化を維持する。

## 承認後に行う作業

- [署名手順](https://plugins.jetbrains.com/docs/intellij/plugin-signing.html)に従い、提出用の秘密鍵と証明書チェーンは権限を限定した署名環境に保管する。提出権限と署名権限を分け、秘密鍵・パスフレーズ・提出トークンは Git、Issue、引数、ログに残さない。漏えい時は提出を止め、資格情報を失効・更新する。
- 署名環境で確定した ZIP に署名する。公開証明書を照合し、`java -jar "$SIGNER" verify -in "$SIGNED_ZIP" -cert "$CERTIFICATE"` で検証する。署名後の ZIP の SHA-256、コミット、CLI 版、Verifier の結果を記録し、この ZIP で導入試験を繰り返す。
- 初回は権限のあるベンダーが [Marketplace の手順](https://plugins.jetbrains.com/docs/intellij/publishing-plugin.html)で審査に提出する。公開範囲を確認し、必要なら [Make Hidden](https://plugins.jetbrains.com/docs/marketplace/hidden-plugin.html) を指定する。非表示でも審査を伴うため事前承認が必要。
- 承認後は配布ページの ID・ベンダー・対応ビルド・版を照合し、新規 IDE で Marketplace から再導入する。Marketplace の再署名を考慮し、提出物と配信物のハッシュを分けて記録する。障害時は追加提出を止め、[対象アップデートの管理](https://plugins.jetbrains.com/docs/marketplace/plugin-updates.html)から配布を停止し、必要に応じて Marketplace サポートに連絡する。影響版と回避策を案内し、新しい版で再検証する。
