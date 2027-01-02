# Support and maintenance / サポート・メンテナンス方針

[日本語](#日本語)

- Ask questions, report bugs, false positives or missing checks, and suggest improvements through [GitHub Issues](https://github.com/AkitoTsukahara/outbound-policy/issues/new/choose) in English or Japanese. Search existing issues first, include the version, environment, expected and observed behavior, and a minimal synthetic example.
- For a security concern use the [security reporting procedure](SECURITY.md). Issues are public: do not include secrets, real customer data, or undisclosed vulnerability details.
- This is a free, MIT-licensed OSS project maintained on a best-effort basis. There is no guaranteed response time, service level, release schedule, or support for old versions or unverified environments. Fixes are prioritized on current main according to severity, reproducibility and available maintenance time. Review the release notes and documented supported environments before updating or deploying.
- Only requests routed through the supported dedicated runtime client are controlled. An offline decision is not proof of DNS, peer, TLS or delivery; report-only is not enforcement. Evaluate suitability for your own environment before production use. Read [privacy and data handling](PRIVACY.md) and [LICENSE](LICENSE).

- The software is provided as-is under the MIT License, without warranties of suitability, correctness, security or uninterrupted operation. Users are responsible for evaluating the documented scope and limitations, verifying results before relying on them, and using the software only where they are authorized to do so. The maintainers do not guarantee or undertake support for undocumented, unsupported, unauthorized or otherwise unintended use; to the extent permitted by applicable law, they are not liable for loss resulting from such use as set out in [LICENSE](LICENSE). Nothing in this notice limits liability that cannot lawfully be limited or changes the permissions granted by the MIT License.

## 日本語

- 質問、不具合、誤検出・検出漏れ、改善提案は日英どちらでも[GitHub Issues](https://github.com/AkitoTsukahara/outbound-policy/issues/new/choose)で受け付けます。既存のIssueを確認し、バージョン・環境・期待した結果・実際の結果・合成データによる最小の再現例を添えてください。
- セキュリティ上の懸念は[セキュリティ報告手順](SECURITY.md)に従ってください。Issueは公開されます。機密情報、実際の顧客データ、未公表の脆弱性の詳細は記載しないでください。
- 無料のMITライセンスのOSSとして、対応可能な範囲で保守します。応答時間、SLA、リリース日程、旧版や未検証環境への対応は保証しません。現在のmainを対象に、重大性、再現性、対応できる時間を考慮して修正します。導入・更新前にリリースノートと対応環境を確認してください。
- 制御対象は対応する専用実行時クライアントを通過するリクエストだけです。通常判定だけではDNS、接続先、TLS、送達の確認になりません。report_onlyは強制遮断ではありません。 本番利用前に自分の環境に適合するか確認してください。[プライバシー方針](PRIVACY.md)と[MITライセンス](LICENSE)もご確認ください。

- 本ソフトウェアはMITライセンスに基づき現状のまま提供され、適合性、正確性、安全性、継続的な動作を保証しません。利用者は記載された対応範囲・制約を確認し、結果を検証したうえで、権限のある環境で利用してください。文書化されていない利用方法、対象外の環境、権限のない利用、その他想定外の利用について開発者は動作やサポートを保証しません。これらの利用により生じる損害については、適用法令で認められる範囲において[MITライセンス](LICENSE)の免責に従い責任を負いません。本方針は法令上免除・制限できない責任を制限せず、MITライセンスが付与する利用許諾を変更しません。
