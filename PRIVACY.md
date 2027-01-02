# Privacy and data handling / プライバシーとデータの取り扱い

Outbound Policy · Last updated / 更新日: 2027-01-02

[日本語](#日本語) · [Security reporting](SECURITY.md) · [Support](SUPPORT.md)

## Product data and network use

- **Offline evaluation:** The Rust core and Wasm/JS evaluator take policy and request observations (which may include a raw URL) supplied by the caller. Offline evaluation, local inventory and CLI comparison do not perform DNS or HTTP requests. Protect configuration, original URLs and inputs in the caller's environment.
- **Actual transmission:** The dedicated HTTPS client and the native sender used by Node.js/PHP webhooks can resolve hostnames and send authorized HTTP requests to the configured destination, including the caller's headers/body as appropriate. DNS resolvers receive hostnames; recipients receive request data. Discovery/report-only may send ordinary policy violations if the guard accepts them. This traffic is not telemetry or a submission to the maintainers. Transport behavior and its limits are documented separately.
- **Diagnostics:** Diagnostic output omits raw URLs, paths, queries, resolved IPs, configuration text, headers and bodies. The caller decides which diagnostic events to retain. Client IDs, timestamps, methods, rule IDs, alias scopes, explicitly approved public origins and local/keyed aliases may still reveal or correlate activity. Store alias keys separately from the records; never share a key or its mapping.
- **IDE:** In trusted projects, policy text, extracted URL literals and selected report inputs are passed to a configured local CLI via standard input. The plugin does not independently persist those inputs/results or forward them to an external service. The user must choose a trusted executable. Untrusted projects do not send project data through this inspection/review path. Review IDE history, synchronization and other plugins separately.

The documented project tools do not submit analysis inputs to a project-operated collection service. This statement covers this project, not the behavior of the caller, hosting provider, IDE, registry, other plugins, CI platform or external service.

## Website, feedback and retention

The project's GitHub Pages site serves static guidance and a demo using fixed illustrative data. The site's own scripts do not send demo inputs or implement analytics tracking. Opening external links or downloading/installing/updating software can contact third-party services, whose data handling and access logging are governed by their own policies. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

Local inputs, reports, configurations, caches and copies made by your environment remain under your control; this project has no central retention period for them. Delete or restrict access to those files and review caller/IDE/CI logging settings. GitHub Issues are public; submissions, account names and comments are processed and retained by GitHub, and copies may persist after removal. Contact the maintainers through [Issues](https://github.com/AkitoTsukahara/outbound-policy/issues/new/choose) without disclosing sensitive information. Changes to this policy are recorded in the repository history.

## 日本語

### 製品が扱う情報と通信

- **オフライン判定:** RustコアとWasm・JSの判定器は、呼び出し元が渡すポリシーとリクエストの観測値（生URLを含み得る）を使います。オフライン判定、ローカル集計、CLIの期間比較ではDNS・HTTPの問い合わせを行いません。設定、元のURL、入力は呼び出し元で保護してください。
- **実際の通信:** 専用HTTPSクライアントとNode.js・PHP Webhookのネイティブ送信機能では、宛先の名前解決や、許可されたHTTPリクエストの送信が発生し、必要に応じて呼び出し元のヘッダー・本文が送られます。DNSリゾルバーにはホスト名、送信先にはリクエスト情報が伝わります。discovery・report_onlyでは、接続ガードが許可すれば通常ルール違反でも送信される場合があります。この通信はテレメトリや開発者へのデータ送信ではありません。
- **診断:** 診断には生URL、パス、クエリ、解決IP、設定全文、ヘッダー、本文を含めません。診断イベントを保存するかは呼び出し元が決めます。クライアントID、時刻、メソッド、ルールID、別名の識別子、明示的に表示を承認した公開Origin、別名から活動の把握・関連付けができる場合があります。別名鍵は記録と分離して保管し、鍵や対応表を共有しないでください。
- **IDE:** 信頼したプロジェクトでは、設定本文、抽出したURLリテラル、選択したレポート入力を指定ローカルCLIの標準入力へ渡します。プラグインはそれらの入力・結果を独自に永続化したり、外部サービスに転送したりしません。信頼できるCLIを指定し、IDEの履歴、同期、他プラグインは別途確認してください。未信頼プロジェクトの検査・閲覧ではプロジェクト入力をCLIに渡しません。

文書化された本プロジェクトのツールは解析入力を開発者が運営する収集サービスに送信しません。呼び出し元、ホスティング提供者、IDE、レジストリ、他プラグイン、CIや外部サービスの動作までは対象としません。

### 紹介サイト、問い合わせ、保存期間

GitHub Pagesの紹介サイトは静的な利用ガイドと固定の合成データによるデモを提供します。サイト独自のスクリプトはデモ入力の送信やアクセス解析用のトラッキングを行いません。外部リンクの閲覧、ダウンロード、導入、更新では第三者のサービスへ通信する場合があります。アクセスログ等の取り扱いはそのサービスの方針に従います。[GitHubのプライバシー方針](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)も参照してください。

手元の入力、レポート、設定、キャッシュ、利用環境が作ったコピーは利用者が管理するため、本プロジェクトによる中央保管期間の設定はありません。ファイルの削除やアクセス制限、呼び出し元・IDE・CIのログ設定の確認を行ってください。GitHub Issuesは公開され、投稿内容・アカウント名・コメントはGitHub上で取り扱われ、削除後も複製が残り得ます。機密事項は記入せず[Issues](https://github.com/AkitoTsukahara/outbound-policy/issues/new/choose)からお問い合わせください。方針の変更はリポジトリ履歴で確認できます。

[Threat model](THREAT_MODEL.md) · [Rust](docs/rust.md) · [Integrations](docs/integrations.md) · [Inventory](docs/inventory.md) · [IDE](docs/intellij.en.md)
