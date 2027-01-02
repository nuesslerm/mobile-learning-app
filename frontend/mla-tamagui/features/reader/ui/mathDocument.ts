import temml from 'temml';
import type { FormulaContent } from './formulaContent';

function text(value: string) {
  return value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
}

function math(expression: string, fallback: string) {
  const markup = temml.renderToString(expression, {
    wrap: 'tex',
    trust: false,
    throwOnError: false,
    maxExpand: 128,
    maxSize: [6, 6],
  });
  const safe = text(fallback);
  return markup.includes('temml-error') ? safe : `<span>${markup}<template>${safe}</template></span>`;
}

export function mathDocument({ expression, fallback, symbols, compact, termsOnly, offset = 0 }: FormulaContent) {
  const heading = termsOnly ? '' : '<header>' + math(expression, fallback) + '</header>';
  const rows = symbols?.map(
    ({ expression, label, meaning }) =>
      `<div><b>${math(expression, label)}</b><section>${text(meaning)}</section></div>`
  );
  return `<!doctype html><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<style>
body { margin:0; color:#f1f5fc; font:${16 + offset}px system-ui; overflow-wrap:anywhere; }
main { padding:5px 0; }
header { font-size:${(compact ? 16 : 18) + offset}px; text-align:center; padding-bottom:6px; }
div { display:grid; grid-template-columns:34% 1fr; gap:14px; align-items:center; padding:7px 0; border-top:1px solid #334057; }
b { color:#98efdc; font-weight:normal; }
span { display:block; }
math { font-family:math; }
</style>
<main>${heading}${rows?.join('') ?? ''}</main>`;
}

// Measure content independently of the WebView height so the outer Reader owns scrolling.
export const measureMath = `
const main = document.querySelector('main');
function measure() {
  for (const host of main.querySelectorAll('span')) {
    const math = host.querySelector('math');
    const fallback = host.querySelector('template');
    if (!math || !fallback || host.scrollWidth <= host.clientWidth) continue;
    host.style.fontSize = '14px';
    if (host.scrollWidth > host.clientWidth && math.children.length > 1) {
      math.replaceWith(...Array.from(math.children).map(term => {
        const part = math.cloneNode(false);
        part.append(term);
        return part;
      }));
    }
    if (host.scrollWidth > host.clientWidth) host.replaceChildren(fallback.content);
  }
  window.ReactNativeWebView.postMessage(String(main.offsetHeight));
}
new ResizeObserver(measure).observe(main);
measure();
true;`;
