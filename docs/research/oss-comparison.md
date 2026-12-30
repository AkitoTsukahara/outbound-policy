# 外部 HTTP 通信を制御する OSS の比較

2026-12-30 ｜ [Issue #2](https://github.com/AkitoTsukahara/outbound-policy/issues/2) · [製品仕様](../../SPEC.md) · [脅威モデル](../../THREAT_MODEL.md)

## 結論

Rust の API 設計は http-acl と agentguard、実接続の制約は Laravel 系と Symfony、段階導入は CI とネットワーク側の製品を参考にする。最初の製品価値は、**通信を観測し、承認前に違反の影響を確認し、適用後も新しい宛先と不要になった許可を見直せること**に置く。既存の CI 製品にも観測や候補作成がある。差別化は、アプリのクライアント単位で同じポリシー版・判断理由を使い、ローカルでこの作業を一巡できる点に置く。

## 読み方

- **文書** は公式 README・API リファレンス・パッケージ情報、**ソース** は公開実装・設定定義の静的確認を指す。表の全行はこのいずれかで、競合製品の実行結果ではない。「未確認」は機能がないという意味ではない。
- **実測** は [Node.js の URL 解析 9 件](verification.md) のみ。実ネットワーク、競合製品のテストスイート、Rust のアダプターは未実行。テスト欄は公開されている検証手段を示す。
- 同名の agentguard はロードマップの Rust / reqwest に合わせ、MukundaKatta の Rust crate を採用。laravel-ssrf-guard は jeffersongoncalves 版を指す。バージョンを明記できない資料は調査日現在の既定ブランチまたは現行文書。提供プランや異なるタグへ既定値を一般化しない。

## 1. どの層で何を止めるか

| 対象・根拠 | 層と対象通信 | 初期状態・許可条件 | DNS と接続先 | redirect |
| --- | --- | --- | --- | --- |
| [A1] http-acl 0.14.0 | Rust ライブラリ。渡された HTTP 要素を評価 | カテゴリごとに allow → deny → 既定。method・host・port・IP は既定拒否、header・path は既定許可。scheme は個別フラグ | 通常と信頼済みの静的対応を保持。実際の解決は利用側 | コア単独では追従を管理しない |
| [A2] http-acl-reqwest 0.14.0 | Rust の reqwest middleware と resolver | 元の要求を ACL 順に検査。resolver と redirect policy の別途設定が必要 | 通常解決では許可 IP・port に絞る。信頼済み静的対応では IP・port 検査を省く | 専用 policy は最大 10 回。各 hop の scheme・host/IP・port・path を確認。header・body・独自検証の再評価に制約 |
| [A3] agentguard 0.1.0 | Rust ライブラリ。明示チェックまたは reqwest middleware | 既定 scheme は HTTP/HTTPS。許可ホスト外は拒否。完全一致と、親自身を含むサブドメイン指定。パス制約なし | URL のホスト文字列を照合。DNS 解決なし | 内部追従の各 hop 再評価は未確認 |
| [P1] laravel-ssrf-guard v1.2.0 | Laravel ライブラリ。検証関数と安全な送信 API | HTTP/HTTPS、非公開 IP を既定拒否。特定の業務用ドメインへの限定は未確認 | A/AAAA を検査し cURL の CURLOPT_RESOLVE で接続先を固定 | safeGet は既定上限 5、各 hop を再検査 |
| [P2] cboxdk/laravel-ssrf | Laravel ライブラリ。ガード経由の送信 | 既定は HTTPS、埋込資格情報不可。host・suffix・IP・CIDR の拒否と scheme の許可 | 送信時に検査・固定し接続後の IP も確認。ブラウザへ渡す URL の検査とは異なる | サーバー側の自動追従を停止 |
| [P3] Symfony HttpClient | PHP クライアント。NoPrivateNetworkHttpClient で装飾 | 装飾時に私設網を既定拒否。8.1 より IP/CIDR 例外。通常クライアントへの適用は明示的 | 8.1 実装は解決結果を設定し primary_ip も監視。proxy 側の最終 IP は検査不能 | 装飾側にホスト検査あり。一般設定の追従上限は 20。8.2 の HTTPS 降格停止とは版を区別 |
| [C1] Harden-Runner | GitHub Actions のジョブ内通信。Action とエージェント | main の action.yml は block。README 導入例は audit を明示。allowed-endpoints で限定 | エージェントに DNS proxy と firewall。HTTP の Origin とソケットの照合は未確認 | ジョブの出口で評価。HTTP の転送時に資格情報を扱う契約は未確認 |
| [C2] Bullfrog | GitHub Actions の Ubuntu hosted runner。コンテナジョブは対象外 | 既定 audit。block では IP・ドメインを指定。必須通信等に既定許可あり | block の DNS は既定 allowed-domains-only。any も選択可 | 転送で発生した新規通信も出口制御の対象。各 hop の URL 審査は未確認 |
| [N1] Cilium | Kubernetes 等のエンドポイント。L3/L4、必要に応じ L7 | default モードは未選択なら許可。原則、egress ポリシーで選択された方向が既定拒否。FQDN・port、L7 で HTTP 条件 | DNS proxy が応答の IP を収集し toFQDNs に反映。名前の完全一致とパターン指定 | 次のフローや可視な L7 要求を判定。アプリの再送判断は対象外 |
| [N2] Istio | サービスメッシュの sidecar を通る外向き通信 | 既定 ALLOW_ANY。REGISTRY_ONLY と ServiceEntry で登録先を管理。公式も単独での出口防御を否定 | ServiceEntry の resolution に依存。DNS と NONE で Host と接続 IP の扱いが変わる | 経由する要求に経路設定を適用。アプリの Location 追従や認証情報の管理は別責務 |

## 2. 導入・監査・テスト・ライセンス

| 対象 | 導入単位・CLI の位置付け | 監査・診断 | 公開テストまたは確認方法 | ライセンス表記 |
| --- | --- | --- | --- | --- |
| [A1] http-acl | Cargo 依存、ACL を構築 | 各条件の判定、独自フック。保存先は利用側 | API 文書の判定例、単体評価 | Apache-2.0 |
| [A2] http-acl-reqwest | Cargo 依存、ClientBuilder と middleware を構成 | 拒否理由・型付き解決エラー | 公開ソースに middleware、パス処理、DNS エラー等のテスト | Apache-2.0 |
| [A3] agentguard | Cargo 依存、reqwest feature は任意 | check の失敗、middleware エラー | README の許可・拒否アサーション。スイートの網羅性は未確認 | MIT |
| [P1] laravel-ssrf-guard | Composer、サービス経由 | BlockedHostException 等 | composer test | MIT |
| [P2] cboxdk/laravel-ssrf | Composer、Http::ssrf() | BlockedUrl 例外 | tests、FakeResolver の差し替え | MIT |
| [P3] Symfony HttpClient | Composer、デコレーターを注入 | TransportException、プロファイリング | Tests ディレクトリ。モックと実 transport を分けて評価する必要あり | MIT |
| [C1] Harden-Runner | workflow のジョブ先頭に Action | Insights、Network Events、ベースライン。プラン差あり | agent の DNS・firewall テスト、README の検証ジョブ | Apache-2.0（Action・agent） |
| [C2] Bullfrog | workflow のステップ | workflow summary、任意の Control Plane | test ディレクトリ、audit と block の例 | MIT |
| [N1] Cilium | クラスター導入、ポリシー適用。Hubble CLI で観測 | フローと policy verdict | 公式 DNS チュートリアルの許可・拒否の疎通確認 | Apache-2.0（リポジトリ代表表記） |
| [N2] Istio | メッシュ導入、宣言設定と istioctl 等で管理 | Envoy access log を有効化して観測 | 公式手順で未登録・登録後の応答とログを比較 | Apache-2.0 |

比較対象の中で CLI は主に管理・観測に用いられる。今回の CLI も記録の解析と設定検証を担当し、実行中の HTTP 通信はアダプターが制御する。例外を取得できることと、履歴や集計を永続的に監査できることは区別した。

## 3. どの設計を取り入れるか

| 観察 | 採用する判断 | 代償・確認事項 |
| --- | --- | --- |
| [A1] は allow が先で、広い許可が狭い拒否を覆い得る | deny 優先、MVP は完全一致。各ルールで条件を閉じる | 許可の記述量が増える。重複・競合を診断する |
| [A2] は resolver と追従設定が独立。[A3] はホスト照合に限定 | アダプター自身が専用クライアントを作成し、能力不足は初期化時に返す | 既存クライアントの任意注入を制限する |
| [P1] と [P2] は追従の方針が異なる。[P3] では proxy が別の信頼境界になる | MVP は追従停止・直接接続。DNS 固定と送信前の相手確認を求める | 追従必須 API と proxy 必須環境は当初非対応 |
| [C1] [C2] は監査と遮断を段階化。[N1] は判断結果も可視化 | 通常判定、ガード、実際の送信結果を別々に保存。候補作成と承認を分離 | 観測範囲やログ欠損を記録するコストがある |
| [N1] [N2] はアプリ外を含めて経路を扱える | 通信の網羅性は実行環境のログと照合する。対象外 SDK を紹介資料にも明記 | アプリ単独でネットワーク全体を保証できない |

## 4. 未解決点と引継ぎ

- **[#4](https://github.com/AkitoTsukahara/outbound-policy/issues/4)**　追記：MIT と npm・IDE 向けの[配布方針](../../ARCHITECTURE.md)を採用。今回、他製品のコード・テスト・設定例は転用していない。再利用候補ごとに版・ファイル・著作権者・LICENSE・NOTICE・変更点・同梱物を確認し、必要な表示と帰属を記録する。表の表記だけでは個別ファイルやクラウドサービスの条件を判断できない。
- **[#6](https://github.com/AkitoTsukahara/outbound-policy/issues/6)・[#9](https://github.com/AkitoTsukahara/outbound-policy/issues/9)**　reqwest の採用版と feature を固定し、送信前の peer 確認、暗黙の再試行、候補以外への接続がないことを検証する。満たせない場合はコネクターを変更する。http-acl-reqwest は比較基準とし、直接依存の採否は保留する。
- **[#8](https://github.com/AkitoTsukahara/outbound-policy/issues/8)**　機密ホストの別名化と対応表の保管方法、比較期間の欠損表示、候補が未承認であることを JSON とテキストの両方で確認する。
- **[#10](https://github.com/AkitoTsukahara/outbound-policy/issues/10)**　PHP 側は cURL の有無、利用 transport、proxy、Laravel の送信経路別に保証範囲を検証する。Rust と同じ安全性を前提にしない。

## 5. 一次資料

| ID | 確認した資料 |
| --- | --- |
| A1 | [http-acl 0.14.0 API](https://docs.rs/http-acl/0.14.0/http_acl/) · [リポジトリとライセンス](https://github.com/hisn-io/http-acl) |
| A2 | [アダプターの設定](https://docs.rs/http-acl-reqwest/0.14.0/http_acl_reqwest/) · [resolver・redirect・テストの実装](https://docs.rs/http-acl-reqwest/0.14.0/src/http_acl_reqwest/lib.rs.html) |
| A3 | [agentguard 0.1.0 の仕様と制限](https://docs.rs/crate/agentguard/0.1.0) · [API](https://docs.rs/agentguard/0.1.0/agentguard/) |
| P1 | [Packagist の版・設定・テスト](https://packagist.org/packages/jeffersongoncalves/laravel-ssrf-guard) · [リポジトリ](https://github.com/jeffersongoncalves/laravel-ssrf-guard) |
| P2 | [Cbox の既定値・制限・FakeResolver](https://github.com/cboxdk/laravel-ssrf) |
| P3 | [Symfony HTTP Client](https://symfony.com/doc/current/http_client.html) · [8.1 の実装](https://github.com/symfony/http-client/blob/8.1/NoPrivateNetworkHttpClient.php) · [テスト・ライセンス](https://github.com/symfony/http-client) |
| C1 | [導入例](https://github.com/step-security/harden-runner) · [main の既定値](https://github.com/step-security/harden-runner/blob/main/action.yml) · [エージェントと試験](https://github.com/step-security/agent) |
| C2 | [Bullfrog の設定・制約・テスト](https://github.com/bullfrogsec/bullfrog) |
| N1 | [適用モード](https://docs.cilium.io/en/stable/security/policy/intro/) · [DNS](https://docs.cilium.io/en/stable/security/dns/) · [L7](https://docs.cilium.io/en/stable/security/policy/layer7/) · [Hubble](https://docs.cilium.io/en/stable/gettingstarted/hubble_intro/) · [リポジトリ](https://github.com/cilium/cilium) |
| N2 | [外部サービス制御の実習](https://istio.io/latest/docs/tasks/traffic-management/egress/egress-control/) · [OutboundTrafficPolicy の制約](https://istio.io/latest/docs/reference/config/networking/sidecar/#OutboundTrafficPolicy) · [リポジトリ](https://github.com/istio/istio) |
