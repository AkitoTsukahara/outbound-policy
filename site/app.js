const $ = selector => document.querySelector(selector);
const en = new URLSearchParams(location.search).get('lang') === 'en';
for (const link of document.querySelectorAll('[data-docs-link]')) link.href = en ? './docs/' : './docs/ja/';
const t = (ja, english) => en ? english : ja;
if (en) {
  document.documentElement.lang = 'en';
  document.title = 'outbound-policy — HTTP destination policies in Rust';
  document.querySelectorAll('[data-en]').forEach(el => el.textContent = el.dataset.en);
  $('#lang').textContent = '日本語';
  $('#lang').lang = 'ja';
  $('.brand').href = '?lang=en';
}
function languageLink() {
  $('#lang').href = (en ? './' : '?lang=en') + location.hash;
}
languageLink();
window.addEventListener('hashchange', languageLink);

const policy = JSON.stringify(demo.policy, null, 2);
for (const token of policy.split(/("[^"]*":?)/)) {
  const part = document.createElement('span');
  part.textContent = token;
  if (token.startsWith('"')) part.className = token.endsWith(':') ? 'key' : 'value';
  $('#policy').append(part);
}

const form = $('#request');
function evaluate() {
  const {client, method, origin, path} = Object.fromEntries(new FormData(form));
  const match = demo.cases.find(([r]) => r.client === client && r.method === method && r.raw_url === origin + path);
  const result = match?.[1];
  const box = $('#decision');
  box.classList.toggle('deny', result?.verdict !== 'allow');
  box.querySelector('b').textContent = result?.verdict.toUpperCase() ?? 'UNKNOWN';
  box.querySelector('code').textContent = result?.reason ?? '';
  box.querySelector('p').textContent = result?.verdict === 'allow'
    ? t('一致したルール', 'Matched rule') + ' · ' + result.rule_ids.join(', ')
    : t('この条件を許可するルールがありません。', 'No rule allows this combination.');
}
form.addEventListener('change', evaluate);
$('#reset').onclick = () => { form.reset(); evaluate(); };
evaluate();

const repo = 'https://github.com/AkitoTsukahara/outbound-policy';
const clone = 'git clone ' + repo + '.git\ncd outbound-policy\n';
const guides = [
  ['cargo run --locked -p outbound-policy-core --example billing',
    t('アプリには cargo add outbound-policy-core@0.1.0 で追加できます。以下の例では Git と Rust stable を使います。', 'Use cargo add outbound-policy-core@0.1.0 in your app. This example uses Git and stable Rust.'),
    t('POST は Allow、GET は Deny と表示されます。判定時に DNS や HTTP は使いません。', 'Expect Allow for POST and Deny for GET. Evaluation performs no DNS or HTTP requests.'), 'docs/rust.md'],
  ['cargo run --locked -p outbound-policy-cli -- --json evaluate examples/billing-enforce.json fixtures/observations.jsonl',
    t('Git と Rust stable を使い、保存したリクエストを一括評価します。', 'With Git and stable Rust, evaluate saved requests in a batch.'),
    t('JSON で2件の結果を返します。GET が拒否されるため終了コードは 1 です。', 'The JSON array contains two decisions. Exit code 1 indicates the denied GET.'), 'docs/cli.md'],
  ['npm install @akito_tsukahara/outbound-policy@0.1.0\nnode -e \'const {Policy} = require("@akito_tsukahara/outbound-policy");\nconst p = new Policy(require("node:fs").readFileSync("examples/billing-enforce.json", "utf8"));\nconsole.log(p.evaluate({client:"billing", method:"POST", raw_url:"https://notify.example/v1/invoices"}));\np.close()\'',
    t('Git、Node.js 22 以上、npmを使用します。', 'Use Git, Node.js 22+ and npm.'),
    t('Wasm 版の判定は allow です。既存の fetch は変更しません。', 'The Wasm evaluator returns allow. Existing fetch calls are unaffected.'), 'docs/integrations.md'],
  ['cargo build --locked -p outbound-policy-webhook\nphp integrations/php/test.php "$PWD/target/debug/outbound-policy-webhook"',
    t('Unix で Git、Rust stable、PHP 8 以上、Python 3 を使用します。', 'Use Git, stable Rust, PHP 8+ and Python 3 on Unix.'),
    t('送信前の拒否と異常応答を試験します。成功時の終了コードは 0 です。実運用には固定宛先の設定が必要です。', 'The tests exercise blocked requests and malformed replies. Expect exit code 0. Configure a fixed destination for real webhooks.'), 'docs/integrations.md'],
  ['cargo build --locked -p outbound-policy-cli\ncli="$PWD/target/debug/outbound-policy"\ncd integrations/intellij\n./gradlew -PpolicyCli="$cli" runIde',
    t('macOS / Linux x86_64 で Git、Rust stable、JDK 21 を使用します。', 'Use Git, stable Rust and JDK 21 on macOS or Linux x86_64.'),
    t('起動した検証用 IDE の Tools → Outbound Policy: Check Local Evaluator で自己診断します。', 'In the sandbox IDE, run Tools → Outbound Policy: Check Local Evaluator.'), 'docs/intellij.md']
];
const buttons = [...document.querySelectorAll('.switch button')];
function guide(index) {
  buttons.forEach((b, i) => b.setAttribute('aria-pressed', String(i === index)));
  const [command, needs, expected, doc] = guides[index];
  $('#command').textContent = clone + command;
  $('#needs').textContent = needs;
  $('#expected').textContent = expected;
  $('#more').href = repo + '/blob/main/' + doc;
  $('#more').textContent = buttons[index].textContent + t(' のガイドを読む ↗', ' guide (Japanese) ↗');
}
buttons.forEach((b, i) => b.onclick = () => guide(i));
guide(0);
document.querySelectorAll('[data-copy]').forEach(button => {
  const label = button.textContent;
  let timer;
  button.onclick = async () => {
    const source = document.getElementById(button.dataset.copy);
    try {
      await navigator.clipboard.writeText(source.textContent);
      button.textContent = t('コピー済み', 'Copied');
    } catch {
      const range = document.createRange();
      range.selectNodeContents(source);
      window.getSelection().removeAllRanges();
      window.getSelection().addRange(range);
      button.textContent = t('選択済み', 'Selected');
    }
    clearTimeout(timer);
    timer = setTimeout(() => button.textContent = label, 1800);
  };
});
