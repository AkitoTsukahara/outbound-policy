# Node.js と PHP で使う

## Node.js 22 以降でオフライン判定する

アプリで `npm install @akito_tsukahara/outbound-policy@0.1.0` を実行します。Rust のインストールは不要です。

<details>
<summary>ソースからビルドして導入する場合</summary>

指定版の Rust、Python 3.9 以降、Node.js と npm を用意し、リポジトリのルートで実行します。初回のツール・依存関係取得にはネットワークを使います。

```sh
export RUSTUP_TOOLCHAIN=$(cat scripts/npm-rust-version)
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --target wasm32-unknown-unknown --component rust-docs
cargo install wasm-bindgen-cli --version 0.2.131 --locked
scripts/build-node.sh
mkdir -p target/npm
(cd packages/core && npm pack --offline --ignore-scripts --pack-destination ../../target/npm)
```

利用するアプリで `npm install --offline --ignore-scripts --no-audit /path/to/outbound-policy/target/npm/akito_tsukahara-outbound-policy-0.1.0.tgz` を実行します。

</details>

[請求通知の設定](../examples/billing.json) をアプリに置き、次のコードを .mjs で実行します。

```js
import { readFileSync } from 'node:fs';
import { Policy } from '@akito_tsukahara/outbound-policy';

const policy = new Policy(readFileSync('billing.json', 'utf8'));
try {
  const result = policy.evaluate({
    client: 'billing', method: 'POST', raw_url: 'https://notify.example/v1/invoices'
  });
  console.log(result.verdict, result.reason); // allow explicit_allow
} finally {
  policy.close();
}
```

設定は重複キーを検出できるように元の JSON 文字列で渡します。複数回の判定に同じインスタンスを使えます。[CLI と同じ入力](cli.md) を使い、Wasm で通常ルールを評価します。DNS 解決、実際の接続先の検査、fetch の捕捉は行いません。

この例の設定は観測用の `report_only` です。オフラインの `evaluate` はどのモードでも送信しません。[遮断用の設定](../examples/billing-enforce.json) を専用クライアントで使うと、許可されない GET は名前解決前に停止します。観測モードを使える Rust クライアントでは、同じ GET もガードを通れば送信されます。

## 固定宛先への JSON Webhook

Node.js または PHP 8 以降の Unix 環境で、管理者が直結を承認した場合に使えます。Rust バイナリは別途 `cargo build --release --locked -p outbound-policy-webhook` で作成します。PHP は [Webhook.php](../integrations/php/Webhook.php) をアプリに配置し、proc_open を利用できる環境で実行します。

実行ファイルは npm パッケージに含まれません。tgz と同じソースコミットからビルドし、送信前に次のコマンドで照合してください。

```sh
target/release/outbound-policy-webhook --version
# {"core":"0.1.0","protocol_version":1,"version":"0.1.0"}
```

`version` と `core` が導入した npm の版に一致し、`protocol_version` が 1 であることを確認します。一致しない場合は送信を開始しないでください。版の表示は発行者の証明には使えません。

**postJson を呼ぶと送信を試みます。** 次の例はビルド元の絶対パスを指定し、[ループバック宛てのプロファイル](../fixtures/webhook.json) と [enforce 設定](../fixtures/webhook-policy.json) で遮断を確認します。

```js
import { postJson } from '@akito_tsukahara/outbound-policy/webhook';
const root = '/path/to/outbound-policy';
const result = await postJson({
  binary: root + '/target/release/outbound-policy-webhook',
  profile: root + '/fixtures/webhook.json',
  policy: root + '/fixtures/webhook-policy.json'
}, { invoice: 42 });
console.log(result.error); // address_forbidden
```

```php
<?php
$root = '/path/to/outbound-policy';
require $root . '/integrations/php/Webhook.php';
$hook = new OutboundPolicy\Webhook(
    $root . '/target/release/outbound-policy-webhook',
    $root . '/fixtures/webhook.json',
    $root . '/fixtures/webhook-policy.json'
);
$result = $hook->postJson(['invoice' => 42]);
echo $result['error']; // address_forbidden
```

- 本番では管理者が実行ファイル、設定、プロファイルを保護し、絶対パスを固定します。Laravel ではこのクラスをサービスとして登録できます。リクエストからファイル名や宛先を選ばせないでください。
- プロファイルで client、固定 HTTPS URL、環境名、信頼する DNS の IP とポート、保護ホスト名と保護・内部 CIDR を指定します。直結を許可できる場合だけ direct を true にします。内部例外、proxy、自動リダイレクト、再試行、任意ヘッダー、認証情報の付与には対応しません。
- 呼び出しごとに子プロセスを起動し、標準入力経由で最大 1 MiB の JSON を渡します。接続処理は [Rust クライアントの制限](rust.md#対応範囲とコスト) に従い、タイムアウト設定は 10 秒です。PHP は同期実行です。
- error と HTTP status を両方確認してください。3xx や 5xx も応答として返し、応答本文を破棄します。event と audit_error は診断用です。子プロセス異常などで送達不明の場合や記録失敗時は自動再送しないでください。既存の fetch、Guzzle、Laravel HTTP Client、SDK の通信は制御されません。

### Webhook の宛先を集計する

既定では宛先は `unknown` で、[インベントリ](inventory.md)は不完全になります。別々の呼び出しを照合する場合は、管理者がプロファイルの `alias_key_file` にランダムな 32 バイトのバイナリファイルの絶対パスを指定します。改行や文字列への変換は不要です。指定したファイルを読み込めない場合や長さが違う場合は送信せず `config_invalid` を返します。

鍵は実行ユーザーだけが読めるようにし、リポジトリや記録には含めないでください。結果の `event` だけを JSONL に保存し、管理下の鍵に対応する `alias_scope` を集計条件の `window.alias_scope` に設定します。鍵を変更したら期間を分けてください。

### 送信結果の確認

Node.js・PHP と送信用バイナリは一緒に更新してください。応答の `protocol_version` は 1 です。旧バイナリの版なし応答でも実際に送信済みの可能性があります。

| 終了コード | status | error | 扱い |
|---|---|---|---|
| 0 | 100〜599 の整数 | null | HTTP 応答あり。503 などのステータスも呼び出し側で確認 |
| 1 | null | 既知の送信前エラー | 未送信。設定や拒否理由を確認 |
| 1 | null | delivery_unknown | 送達不明。自動再送しない |

起動できなかったと確定した場合は `adapter_unavailable`、矛盾・未知の版や理由・破損・期限切れ・出力超過は `delivery_unknown` の例外になります。親側の期限は 15 秒、標準出力は最大 1 MiB です。PHP はコンストラクターの第 4 引数 `timeoutMs` で 1〜15000 ミリ秒を指定できます。入力の書き込み、応答の読み込み、終了待ちで一つの期限を共有します。
