# Support and maintenance / サポート・メンテナンス方針

[日本語](#日本語)

- Ask questions, report bugs, false positives or missing checks, and suggest improvements through [GitHub Issues](https://github.com/AkitoTsukahara/outbound-policy/issues/new/choose) in English or Japanese. Search existing issues first, include the version, environment, expected and observed behavior, and a minimal synthetic example.
- For a security concern use the [security reporting procedure](SECURITY.md). Issues are public: do not include secrets, real customer data, or undisclosed vulnerability details.
- This is a free, MIT-licensed OSS project maintained on a best-effort basis. There is no guaranteed response time, service level, release schedule, or support for old versions or unverified environments. Fixes are prioritized on current main according to severity, reproducibility and available maintenance time. Review the release notes and documented supported environments before updating or deploying.
- Only requests routed through the supported dedicated runtime client are controlled. An offline decision is not proof of DNS, peer, TLS or delivery; report-only is not enforcement. Evaluate suitability for your own environment before production use. Read [privacy and data handling](PRIVACY.md) and [LICENSE](LICENSE).

## 日本語

- 質問、不具合、誤検出・検出漏れ、改善提案は日英どちらでも[GitHub Issues](https://github.com/AkitoTsukahara/outbound-policy/issues/new/choose)で受け付けます。既存のIssueを確認し、バージョン・環境・期待した結果・実際の結果・合成データによる最小の再現例を添えてください。
- セキュリティ上の懸念は[セキュリティ報告手順](SECURITY.md)に従ってください。Issueは公開されます。機密情報、実際の顧客データ、未公表の脆弱性の詳細は記載しないでください。
- 無料のMITライセンスのOSSとして、対応可能な範囲で保守します。応答時間、SLA、リリース日程、旧版や未検証環境への対応は保証しません。現在のmainを対象に、重大性、再現性、対応できる時間を考慮して修正します。導入・更新前にリリースノートと対応環境を確認してください。
- 制御対象は対応する専用実行時クライアントを通過するリクエストだけです。通常判定だけではDNS、接続先、TLS、送達の確認になりません。report_onlyは強制遮断ではありません。 本番利用前に自分の環境に適合するか確認してください。[プライバシー方針](PRIVACY.md)と[MITライセンス](LICENSE)もご確認ください。
