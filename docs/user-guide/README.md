# User documentation source / 利用者向けドキュメントの編集

- [English documentation](https://akitotsukahara.github.io/outbound-policy/docs/)
- [日本語ドキュメント](https://akitotsukahara.github.io/outbound-policy/docs/ja/)

The source for both languages is `content.json`. The generated static HTML is checked in under `site/docs/`; it uses the local shared stylesheet and optional clipboard script. No external assets or JavaScript dependencies are needed. Edit the corresponding English and Japanese pages together, preserve their page IDs, and regenerate from the project root:

```sh
node scripts/render-user-docs.cjs
node scripts/render-user-docs.cjs --check
```

For a local preview, open `site/docs/index.html` in a browser. The actual GitHub Pages URL is the public entry; follow the repository's existing publication procedure. Keep stable-release installation steps separate from source/development previews. Use synthetic example inputs and do not claim that an example, UI test or live connection has been tested unless it actually has.

日本語・英語の本文は `content.json` を編集し、上記コマンドで再生成・照合してください。HTMLは直接編集せず、スタイルは `site/docs/docs.css`、任意のコピー操作は `site/docs/docs.js` を調整します。配布版・開発版の区別、実施した検証と未検証事項を明確にし、公開先の既存運用手順に従ってください。

## Published package quickstart check / 公開版のクイックスタート検証

```sh
node scripts/test-user-quickstart.cjs --check   # compare source blocks/version only; no install or execution
node scripts/test-user-quickstart.cjs           # fetch exact published packages, then execute the guide's Rust/Node snippets
```

The second command needs Rust, Node.js/npm and registry access. It uses new temporary projects, a separate Cargo home and npm cache, installs the documented stable version exactly, compares the actual stdout to the displayed expected results, and removes the temporary projects afterward. Package retrieval uses the network; the examples use synthetic values and do not send application requests. This verifies only the Rust and Node.js examples, not CLI, browser, IDE or network-delivery behavior. These checks run in the separate documentation quickstart workflow.

2番目のコマンドはレジストリから指定版を取得し、ドキュメント本文のRust/Node.jsの例を新規プロジェクトで実行して、期待出力と比較します。依存取得の通信は行いますが、サンプルは合成値で実通信はしません。CLI、ブラウザー、IDE、実送信の検証とは区別してください。
