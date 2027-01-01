# CLI・Wasm と実行時連携の選定

通常判定は Rust の Observation と CompiledPolicy に集約する。CLI と Node.js は同じ JSON を渡す。生 URL を JS の URL オブジェクトに変換すると元の表記が失われるため文字列で受け取る。マスク済みの診断からパスや解決 IP を推定しない。

| 方式 | 配布と負荷 | DNS・リダイレクト・対象外 |
|---|---|---|
| [wasm-bindgen](https://wasm-bindgen.github.io/wasm-bindgen/reference/deployment.html) の Node.js 出力 | npm に JS、型、Wasm を同梱。初回ロードと判定ごとの JSON 変換が必要。コンパイル済みポリシーを再利用 | 通信なし。fetch やブラウザの接続先は保証できない |
| [Node.js のカスタム dispatcher](https://nodejs.org/api/globals.html#custom-dispatcher) | JS で統合できるが Undici の版と接続管理に依存 | 指定した要求が対象。再解決、接続共有、peer、各 hop の再検査を実証するまで制御対象外 |
| [Laravel の Guzzle オプション](https://laravel.com/docs/13.x/http-client#guzzle-options)・[Guzzle](https://docs.guzzlephp.org/en/stable/request-options.html#allow-redirects) | Composer 経由の導入候補。ミドルウェアから別プロセスを毎回起動するコストは避けられる | リダイレクト設定と handler の挙動に依存。URL の事前評価だけでは実接続を検査できない。独自 SDK も対象外 |
| 採用した子プロセス | OS・CPU 別 Rust バイナリの別途配置が必要。毎回起動、設定検証、DNS・TLS の負荷。低頻度の通知向け | 固定 HTTPS 宛てのみ。Rust で全候補検査、IP 固定、peer 照合。自動追従なし。別経路にフォールバックしない |

性能差は未実測。#12 で起動時間、継続判定の遅延、メモリと同時実行負荷を測る。高頻度向けに Node-API と PHP 常駐ワーカーを比較し、設定更新・プロセス分離・キャンセル時の送達不明を試験する。ネイティブ統合は再解決と接続再利用を含めて隔離試験で確認する。バイナリ配布前に対象 OS、署名、依存物の帰属、更新手順を確定する。

## 再現手順

[ビルド準備](../integrations.md) に加え [TypeScript のテスト環境](npm.md)、Unix の PHP 8 以降と proc_open、Node.js 22 以降を用意し、直結を許可された環境で `scripts/test-node.sh` を実行する。npm pack と一時ディレクトリへのインストールは offline、install script 無効。テストは [F01–F03](../research/verification.md) を参照。公開対象は `@akito_tsukahara/outbound-policy` に限定する。

wasm-bindgen、shared、macro、macro-support とビルド用 CLI は 0.2.131、ビルド依存 bumpalo は 3.20.4。MIT OR Apache-2.0 の MIT を選択し、[著作権と許諾文](../../packages/core/NOTICES.txt) を同梱する。CLI 自体は配布しない。更新時は crate の固定版と CI の公式配布物・SHA-256 を同期し、Cargo.lock と表記を確認する。公開前に Wasm に含まれる推移依存も含めて再確認する。
