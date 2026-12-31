# JetBrains Marketplace 0.1.0 公開前の検証記録

[Issue #30](https://github.com/AkitoTsukahara/outbound-policy/issues/30) のローカル検証。対象コミットは `131518ca8ec4b446b01abc6c3548f574da98d6b7`。macOS x86_64、JDK 21、Gradle 9.0.0、IntelliJ IDEA 2026.1 (IU-261.22158.277) を使用した。[再実行と提出の手順](../development/marketplace.md)を参照。

## 確認結果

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

## 提出前に残る確認

- 公開検索では同一 ID・名称の登録を確認できなかった。ID の利用可否、商標、ベンダー名と提出権限は未確定。
- GUI を自動操作できず、Install Plugin from Disk、信頼前後の操作、補完、キャンセル、比較画面の手動確認と IDE 全体の撮影は未実施。対象ビルドでは Java と JSON は必須で、無効化を試しても再ロードされた。両依存を外せる環境での動作は未確認。
- 提出用証明書での署名、最終 ZIP の再検証、審査提出と公開は未実施。

## 内部レビュー後の再検証

対象は `a536c611c9f1bfc24035480c16d6d90b6e1c478e`。上記の初回検証から Java の型解決条件が変わった。インデックスのない既定プロジェクトでは完全修飾名も UNKNOWN になる。

- Gradle のプロジェクトテスト12件と、修正前に失敗した一時的な再現テスト3件に合格。未解決の Java 呼び出しと配列型の CLI 版を UNKNOWN とし、空白だけの設定に invalid_schema を表示。型スタブを使うテストでは ALLOW・DENY の位置も確認した。
- 署名前 ZIP の SHA-256 は `404ca82a4649c603d98f6c308a1ca9939324eb2c0cf586e49d61b1282fd925f6`。一時鍵で署名・検証した ZIP は `6b567c1043fa2e0eabec42dd0eb45f5be70af6be9ca7642a5f22a94c96805956`。後者で IU-261.22158.277 の Plugin Verifier は Compatible。
- テスト署名 ZIP を展開した macOS の隔離環境で、GUI を有効にした runIde と一時的な ApplicationStarter を使用した。実際の入力ダイアログで今回・前回の6ファイルを選択し、確定時の順序を検証した。別途同じ入力を CLI に渡して結果ダイアログを開き、読み取り専用の本文に新規違反があることを確認した。
- IDE のデーモンが product-info.json を検出できないエラーを記録したが、両ダイアログの自動操作は完了した。メニューからの一連の操作、手動インストール、信頼設定の切り替えは未検証。
