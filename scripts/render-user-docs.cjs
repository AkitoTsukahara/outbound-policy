'use strict';
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..');
const render = function(data){
const e=s=>String(s).replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;").replace(/'/g,"&#39;");
const file=(lang,id)=>["site","docs",...(lang==="ja"?["ja"]:[]),...(id?[id]:[]),"index.html"].join("/");
function rel(from,to){const a=from.split("/").slice(0,-1),b=to.split("/");while(a.length&&b.length&&a[0]===b[0]){a.shift();b.shift()}return "../".repeat(a.length)+b.join("/")}
const out={};const languages=["en","ja"];
for(const lang of languages){const pages=data.langs[lang],ja=lang==="ja",other=ja?"en":"ja",t=(en,jp)=>ja?jp:en;
if(pages.map(p=>p.id).join(",")!==data.langs[other].map(p=>p.id).join(","))throw new Error("Unmatched language pages");
for(let i=0;i<pages.length;i++){const p=pages[i],path=file(lang,p.id);const href=x=>rel(path,x),pageLink=(l,id)=>href(file(l,id));const nav=(a,b)=>pages.slice(a,b).map(q=>`<li><a href="${e(pageLink(lang,q.id))}"${q.id===p.id?' aria-current="page"':''}>${e(q.title)}</a></li>`).join("");
if(p.sections.every(s=>s.id)){const snippets=page=>page.sections.flatMap(s=>s.blocks.filter(b=>b.type==="code").map(b=>[b.lang,b.code]));if(JSON.stringify(snippets(p))!==JSON.stringify(snippets(data.langs[other][i])))throw new Error("Unmatched language examples: "+p.id);}
const sectionId=n=>p.sections[n].id||`section-${n+1}`;const ids=p.sections.map((_,n)=>sectionId(n));if(ids.some(id=>!/^([a-z0-9]+-)*[a-z0-9]+$/.test(id))||new Set(ids).size!==ids.length)throw new Error("Invalid or duplicate section IDs: "+p.id);if(p.sections.filter(s=>s.id).map(s=>s.id).join(",")!==data.langs[other][i].sections.filter(s=>s.id).map(s=>s.id).join(","))throw new Error("Unmatched language sections: "+p.id);const sections=p.sections.map((s,n)=>`<section id="${sectionId(n)}"><h2>${e(s.title)}</h2>\n${s.blocks.map((b)=>{switch(b.type){case "p":return `<p>${e(b.text)}</p>`;case "list":return `<ul>${b.items.map(x=>`<li>${e(x)}</li>`).join("")}</ul>`;case "table":return `<div class="table-wrap" tabindex="0"><table><thead><tr>${b.head.map(h=>`<th scope="col">${e(h)}</th>`).join("")}</tr></thead><tbody>${b.rows.map(row=>`<tr>${row.map((v,j)=>j===0?`<th scope="row">${e(v)}</th>`:`<td>${e(v)}</td>`).join("")}</tr>`).join("")}</tbody></table></div>`;case "code":return `<div class="code-block"><div class="code-head"><span>${e(b.label)}</span><button class="copy" type="button" hidden>${t("Copy","コピー")}</button></div><pre><code class="language-${e(b.lang)}">${e(b.code)}</code></pre></div>`;case "links":return `<ul class="links">${b.links.map(([url,label])=>`<li><a href="${e(url)}">${e(label)}</a></li>`).join("")}</ul>`;default:throw new Error("Unknown block: "+b.type);}}).join("\n")}</section>`).join("\n");
const prev=i?`<a rel="prev" href="${e(pageLink(lang,pages[i-1].id))}">${t("Previous: ","前へ：")}${e(pages[i-1].title)}</a>`:"<span></span>",next=i+1<pages.length?`<a rel="next" href="${e(pageLink(lang,pages[i+1].id))}">${t("Next: ","次へ：")}${e(pages[i+1].title)}</a>`:"";
const homepage=href("site/index.html")+(ja?(data.name==="CSP Inspector"?"":"?lang=ja"):(data.name==="CSP Inspector"?"":"?lang=en"));const home=ja&&data.name==="CSP Inspector"?href("site/ja/index.html"):homepage;
out[path]=`<!doctype html>
<!-- Generated from docs/user-guide/content.json by scripts/render-user-docs.cjs. Edit source, then regenerate. -->
<html lang="${lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="description" content="${e(p.lead)}">
<title>${e(p.title)} · ${e(data.name)} ${t("Docs","ドキュメント")}</title>
<link rel="stylesheet" href="${e(href("site/docs/docs.css"))}">
<script defer src="${e(href("site/docs/docs.js"))}"></script>
</head>
<body>
<a class="skip" href="#main">${t("Skip to content","本文へ移動")}</a>
<header class="top"><div class="top-inner"><a class="brand" href="${e(home)}">${e(data.name)}</a><span class="version">v${e(data.version)}</span><nav aria-label="${t("Project","プロジェクト")}"><a href="${e(pageLink(lang,""))}">${t("Docs","ドキュメント")}</a><a href="${e(data.repo)}">GitHub</a><a lang="${other}" hreflang="${other}" href="${e(pageLink(other,p.id))}">${t("日本語","English")}</a></nav></div></header>
<div class="layout">
<aside class="sidebar"><nav aria-label="${t("Documentation navigation","ドキュメントナビゲーション")}">
<div class="nav-title">${t("Getting started","はじめに")}</div><ul>${nav(0,3)}</ul>
<div class="nav-title">${t("Usage & reference","利用・リファレンス")}</div><ul>${nav(3,pages.length)}</ul>
<div class="nav-title">${t("Project","プロジェクト")}</div><ul><li><a href="${e(data.release)}">${t("Release files","配布物")}</a></li><li><a href="${e(data.repo+"/blob/main/SUPPORT.md")}">${t("Support","サポート")}</a></li><li><a href="${e(data.repo+"/blob/main/SECURITY.md")}">${t("Security reporting","セキュリティ報告")}</a></li><li><a href="${e(data.repo+"/blob/main/PRIVACY.md")}">${t("Privacy","プライバシー")}</a></li></ul>
</nav></aside>
<main id="main"><div class="breadcrumb">${t("Documentation","ドキュメント")} / v${e(data.version)}</div><h1>${e(p.title)}</h1><p class="lead">${e(p.lead)}</p>
${sections}
<nav class="pagination" aria-label="${t("Previous and next","前後のページ")}">${prev}${next}</nav></main>
<aside class="toc"><nav aria-label="${t("On this page","このページの内容")}"><div class="nav-title">${t("On this page","このページの内容")}</div><ul>${p.sections.map((s,n)=>`<li><a href="#${sectionId(n)}">${e(s.title)}</a></li>`).join("")}</ul></nav></aside></div>
<footer><a href="${e(home)}">${e(data.name)}</a><span>${t("MIT licensed","MITライセンス")}</span><a href="${e(data.repo+"/issues/new/choose")}">${t("Feedback","フィードバック")}</a></footer>
</body></html>\n`;
}}
return out;
};
const data = JSON.parse(fs.readFileSync(path.join(root, 'docs/user-guide/content.json'), 'utf8'));
const generated = render(data);
const check = process.argv.includes('--check');
let stale = false;
for (const [name, content] of Object.entries(generated)) {
  const target = path.join(root, name);
  if (check) {
    if (!fs.existsSync(target) || fs.readFileSync(target, 'utf8') !== content) {
      console.error('Stale documentation page:', name);
      stale = true;
    }
  } else {
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, content);
  }
}
if (stale) process.exitCode = 1;
else console.log(Object.keys(generated).length + ' documentation pages ' + (check ? 'verified' : 'generated'));
