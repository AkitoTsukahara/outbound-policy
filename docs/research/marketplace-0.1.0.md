# JetBrains Marketplace 0.1.0 公開前の検証記録

## 2026.3 の提出候補（2027-01-01 UTC）

**提出保留。** [Issue #30](https://github.com/AkitoTsukahara/outbound-policy/issues/30) の対象は IDEA 2026.3（263.*）、macOS と Linux の x86_64。CLI は同じリビジョンから利用者が別途ビルドする。GitHub Releases の検証キットとは別の ZIP。今回の ZIP と CLI は[同じソース](https://github.com/AkitoTsukahara/outbound-policy/tree/0a84bb5a792c14b665841476e8f4f717771a5a09)から作成。署名には一時鍵のみを使用。

| IDEA | ビルド | Plugin Verifier 1.411 |
| --- | --- | --- |
| 2026.3.0.1 | IU-263.7307.353 | Compatible |
| 2026.3.1 | IU-263.8311.190 | Compatible |
| 2026.3.2 | IU-263.9005.84 | Compatible |

同一のテスト署名 ZIP を使用。IDE 同梱モジュールのレイアウト警告あり。前二つは Apple Silicon 向け IDE のディスクイメージを読み取り専用で参照した静的検査。[M4 の CLI 起動と GUI 試験](https://github.com/AkitoTsukahara/outbound-policy/issues/48) は未完了で、arm64 の対応表明は保留する。

- macOS x86_64、JDK 21、Gradle 9.9.4、2026.3.2 で 14 件成功。CLI 設定、補完、Java のコレクション・未解決呼び出し、診断位置、比較、キャンセルと CLI 欠落を含む。Rust の fmt、Clippy、workspace テストと同一版 CLI の切り戻しも成功。
- R20 で署名前後の JAR の一致を確認。余分なファイル、内容の異なる JAR、IU-261 の指定を個別に拒否した。
- 公開一覧の表示名検索（Outbound Policy）で完全一致なし。IU-263.9005.84 指定の ID 照会は dev.outboundpolicy.idea が 404、対照の org.jetbrains.kotlin が 200。公開照会だけで名称や ID の確保、商標の利用可否は判断できない。
- [AkitoTsukahara](https://plugins.jetbrains.com/vendor/AkitoTsukahara) の管理者権限と新規プラグイン提出画面でのベンダー選択を確認。ベンダーサイトを [GitHub プロフィール](https://github.com/AkitoTsukahara) に変更し、再読み込み後の表示を確認した。アップロードや審査提出は行っていない。
- R20 でベンダー名、ベンダーサイト、製品ページのいずれかを変更したテスト用 ZIP を個別に拒否した。手動検証用の Billing.java は JDK 21 でコンパイルでき、同梱する 2 期間のレポートを CLI で比較できた。

| 対象 | SHA-256 |
| --- | --- |
| 署名前 ZIP | c19d03e9a9fd0730eb84865d9dac01ea219aaa7d3c970928082d80d83531e067 |
| テスト署名 ZIP | 7d3c99c12354db29b07623f66c0d1000d331c59b64890ce10229082a998131a8 |
| macOS x86_64 CLI | 02a46cc980f07998d9d3628d02ace5672b8ad3de24309a8cff15e7bacb0effb3 |

### 提出前の残作業

1. 登録済み連絡先の受信可否と名称・商標の利用可否を確認する。最終版の ZIP と CLI に対応するソースを確定する。
2. 対象 OS のクリーンな IDE で手動導入、信頼切り替え、通常メニュー、補完・Java・比較の実操作を確認し、架空データで画面を収録する。外せない任意依存は未検証と記録する。
3. 承認後、[署名・提出手順](../development/marketplace.md) に従い、最終 ZIP を提出用証明書で署名して再検証する。

## 過去の記録（2026.1）

[Issue #30](https://github.com/AkitoTsukahara/outbound-policy/issues/30) のローカル検証。対象コミットは `131518ca8ec4b446b01abc6c3548f574da98d6b7`。macOS x86_64、JDK 21、Gradle 9.0.0、IntelliJ IDEA 2026.1 (IU-261.22158.277) を使用した。[再実行と提出の手順](../development/marketplace.md)を参照。

### 確認結果

- Rust の fmt、Clippy、ワークスペーステスト（51件）に合格。scripts/check-idea-cli.sh でリリースビルドのハッシュ一覧のテスト署名、絶対パスからの実行と版の照合を確認。同一ビルドの配置先を切り替えて元に戻した。異なる公開版間の更新試験は初版のため未実施。
- Gradle の test（10件）と buildPlugin、python3 scripts/release.py ide に合格。Java PSI のコレクション操作を含む検査を実行。掲載用の[入力画面](../images/idea-inputs.png)と[比較画面](../images/idea-comparison.png)はテスト環境で実際のパネルにサンプルを表示して出力した。
- Marketplace ZIP Signer 0.1.45 で一時証明書による署名と検証に成功。テスト鍵は削除済み。Plugin Verifier 1.411 は署名前後とも Compatible。IDE 同梱モジュールのクラスパス警告あり。
- テスト署名 ZIP を隔離環境に展開し、一時的な ApplicationStarter でアクション登録、設定エラーの位置、Java の許可候補1件・拒否候補1件・不明2件、2期間の新規違反と未承認候補を確認。起動時に他の同梱プラグインの依存エラーも出たため、IDE 全体の正常動作は未確認。

## ローカル生成物の SHA-256

テスト署名済み ZIP は提出不可。再署名時には値が変わる。

| 対象 | SHA-256 |
| --- | --- |
| 署名前 ZIP | b030ab6e6a1630366e76c1d1dfbc22dd3a9887dc511c9fcccb643e0316b63e76 |
| テスト署名 ZIP | ab4700a56df17f1a0546bd699aa3e8d17f6c081cb69c9c5d0980328129c07fa5 |
| macOS CLI | 02a46cc980f07998d9d3628d02ace5672b8ad3de24309a8cff15e7bacb0effb3 |

### 当時の残作業

- 公開検索では同一 ID・名称の登録を確認できなかった。ID の利用可否、商標、ベンダー名と提出権限は未確定。
- GUI を自動操作できず、Install Plugin from Disk、信頼前後の操作、補完、キャンセル、比較画面の手動確認と IDE 全体の撮影は未実施。対象ビルドでは Java と JSON は必須で、無効化を試しても再ロードされた。両依存を外せる環境での動作は未確認。
- 提出用証明書での署名、最終 ZIP の再検証、審査提出と公開は未実施。

## 内部レビュー後の再検証

対象は `a536c611c9f1bfc24035480c16d6d90b6e1c478e`。上記の初回検証から Java の型解決条件が変わった。インデックスのない既定プロジェクトでは完全修飾名も UNKNOWN になる。

- Gradle のプロジェクトテスト12件と、修正前に失敗した一時的な再現テスト3件に合格。未解決の Java 呼び出しと配列型の CLI 版を UNKNOWN とし、空白だけの設定に invalid_schema を表示。型スタブを使うテストでは ALLOW・DENY の位置も確認した。
- 署名前 ZIP の SHA-256 は `404ca82a4649c603d98f6c308a1ca9939324eb2c0cf586e49d61b1282fd925f6`。一時鍵で署名・検証した ZIP は `6b567c1043fa2e0eabec42dd0eb45f5be70af6be9ca7642a5f22a94c96805956`。後者で IU-261.22158.277 の Plugin Verifier は Compatible。
- テスト署名 ZIP を展開した macOS の隔離環境で、GUI を有効にした runIde と一時的な ApplicationStarter を使用した。実際の入力ダイアログで今回・前回の6ファイルを選択し、確定時の順序を検証した。別途同じ入力を CLI に渡して結果ダイアログを開き、読み取り専用の本文に新規違反があることを確認した。
- IDE のデーモンが product-info.json を検出できないエラーを記録したが、両ダイアログの自動操作は完了した。メニューからの一連の操作、手動インストール、信頼設定の切り替えは未検証。
