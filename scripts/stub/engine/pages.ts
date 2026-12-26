// The built screens of the made-up shop, as HTML, which the pictures in fixtures/refunds were taken of:
//   bun scripts/stub/engine/pages.ts <folder>   writes those pages, one for each picture.
import path from 'node:path';
import { builtFile, DESIGN_THEMES, designMeta, type DesignState } from '../../../shared/build/design';

const CSS = `*{box-sizing:border-box;margin:0;padding:0}
html[data-theme=light]{--bg:#fefdfd;--side:#f7f7f5;--fill:#ededeb;--line:#00000017;--text:#1f1f1f;--soft:#6c6c6c;--main:#171717;--on:#fefdfd;--bad:#b3261e}
html[data-theme=dark]{--bg:#191919;--side:#1f1f1f;--fill:#2a2929;--line:#ffffff1a;--text:#fff;--soft:#bbb;--main:#fff;--on:#191919;--bad:#ff8a80}
body{background:var(--bg);color:var(--text);font:20px/28px system-ui,sans-serif;min-height:100vh}
nav{display:flex;gap:32px;padding:18px 64px;background:var(--side);border-bottom:1px solid var(--line)}nav b{flex:1}nav span{color:var(--soft)}
main{padding:36px 64px;max-width:1040px}h1{font-size:34px;line-height:44px;font-weight:600}small{display:block;font-size:17px;line-height:24px;color:var(--soft)}
header{display:flex;justify-content:space-between;align-items:center;margin-bottom:24px}b{font-weight:500}
button{font:inherit;font-weight:500;height:52px;padding:0 24px;border-radius:12px;border:1px solid var(--line);background:none;color:inherit;white-space:nowrap}.main{background:var(--main);color:var(--on);border:0}
.row{display:flex;align-items:center;gap:20px;padding:16px 0;border-top:1px solid var(--line)}.row div{flex:1}.thumb{flex:none!important;width:68px;height:60px;border-radius:10px;background:var(--fill)}
.tick{flex:none!important;width:30px;height:30px;border-radius:8px;border:2px solid var(--soft)}.tick.on{background:var(--main);border-color:var(--main)}
.box{border-radius:12px;background:var(--fill);padding:16px 20px;margin:12px 0 20px;min-height:60px;color:var(--soft)}.foot{display:flex;align-items:center;gap:20px;margin-top:24px}.bad{color:var(--bad)}
.bar{height:16px;border-radius:8px;background:var(--fill)}.note{border:1px dashed var(--line);border-radius:16px;padding:96px 24px;text-align:center}.note button{margin-top:20px}
.empty,.loading,.failed{display:none}html[data-state=empty] .filled,html[data-state=loading] .filled,html[data-state=failed] .filled{display:none}
html[data-state=empty] .empty,html[data-state=loading] .loading,html[data-state=failed] .failed{display:block}`;

const top = (on: string) =>
  `<nav><b>Demo shop</b>${['Orders', 'Refunds', 'Products'].map((n) => (n === on ? `<div>${n}</div>` : `<span>${n}</span>`)).join('')}</nav>`;
const ITEMS = [
  ['Desk lamp', '249 kr'],
  ['Notebook, pack of three', '80 kr'],
];

function order() {
  const items = ITEMS.map(
    ([name, price]) =>
      `<div class="row"><div class="thumb"></div><div><b>${name}</b><small>1 piece</small></div>${price}</div>`,
  );
  const ask = `<div class="foot"><button class="main">Ask refund</button><small>Until 30 days after you paid</small></div>`;
  return `${top('Orders')}<main><header><div><h1>Order 1042</h1><small>Paid 12 December, sent the day after</small></div></header>${items.join('')}<div class="row"><div>Shipping</div>49 kr</div>${ask}</main>`;
}

function form() {
  const items = ITEMS.map(
    ([name, price], i) =>
      `<div class="row"><div class="tick${i ? '' : ' on'}"></div><div><b>${name}</b></div>${price}</div>`,
  );
  const failed = `<p class="failed bad">The refund was not sent. Try again.</p>`;
  return `${top('Orders')}<main><header><div><h1>What went wrong?</h1><small>Order 1042</small></div></header>${items.join('')}<div class="row" style="padding-bottom:0"><b>Reason</b></div><div class="box" style="margin-top:0">The lamp does not turn on</div>${failed}<div class="foot"><button class="main">Submit</button><button>Cancel</button></div></main>`;
}

function list() {
  const rows = [
    ['Order 1042', 'Desk lamp. It does not turn on', '249 kr'],
    ['Order 1038', 'Notebook, pack of three. Wrong colour', '80 kr'],
    ['Order 1035', 'Tea towel. Changed my mind', '120 kr'],
  ].map(
    ([name, why, sum]) =>
      `<div class="row"><div><b>${name}</b><small>${why}</small></div>${sum}<button>Refuse</button><button class="main">Approve</button></div>`,
  );
  const note = (state: string, title: string, text: string, button: string) =>
    `<div class="note ${state}"><b>${title}</b><small>${text}</small><button>${button}</button></div>`;
  const waiting =
    '<div class="row"><div><p class="bar" style="width:30%"></p><br><p class="bar" style="width:55%"></p></div></div>';
  return `${top('Refunds')}<main><header><div><h1>Refunds</h1><small>Oldest first</small></div></header><div class="filled">${rows.join('')}</div>${note('empty', 'No refunds are waiting', 'A new one shows here as soon as a customer asks.', 'See old refunds')}<div class="loading">${waiting.repeat(4)}</div>${note('failed', 'The refunds could not be loaded', 'Nothing was paid back or refused.', 'Try again')}</main>`;
}

const SCREENS: Record<string, () => string> = { order, form, list };
// The states that cannot occur.
const WITHOUT: Record<string, string> = { order: 'empty, loading, failed', form: 'empty, loading' };

function page(id: string, state: DesignState = 'filled', theme = 'light') {
  const without = WITHOUT[id] ? `<meta name="design-without" content="${WITHOUT[id]}">` : '';
  return `<!doctype html><html data-state="${state}" data-theme="${theme}"><head><meta charset="utf-8">${without}<style>${CSS}</style></head><body>${SCREENS[id]()}</body></html>\n`;
}

// The pictures of a built screen, in every state it has.
export const picturesOf = (id: string) =>
  designMeta(page(id)).states.flatMap((state) =>
    DESIGN_THEMES.map((theme) => ({ state, theme, file: builtFile(id, state, theme) })),
  );

if (import.meta.main)
  for (const id of Object.keys(SCREENS))
    for (const { state, theme, file } of picturesOf(id))
      await Bun.write(path.join(process.argv[2], `${file}.html`), page(id, state, theme));
