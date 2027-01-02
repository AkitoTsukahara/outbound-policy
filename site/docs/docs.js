'use strict';
// Clipboard is optional; all content, language and page navigation work without JavaScript.
const ja = document.documentElement.lang === 'ja';
for (const button of document.querySelectorAll('.copy')) {
  button.hidden = false;
  const label = button.textContent;
  let timer;
  button.addEventListener('click', async () => {
    const code = button.closest('.code-block').querySelector('code');
    try {
      await navigator.clipboard.writeText(code.textContent);
      button.textContent = ja ? 'コピーしました' : 'Copied';
    } catch {
      const selection = window.getSelection();
      const range = document.createRange();
      range.selectNodeContents(code);
      selection.removeAllRanges();
      selection.addRange(range);
      button.textContent = ja ? '選択済み：Ctrl/⌘+C' : 'Selected: Ctrl/⌘+C';
    }
    clearTimeout(timer);
    timer = setTimeout(() => { button.textContent = label; }, 2500);
  });
}
