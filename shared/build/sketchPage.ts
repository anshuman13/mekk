import { DESIGN_STATES, type DesignState } from './design.js';

// A sketch from its pictures as one page, for every place that shows an HTML design: the state and the theme on <html>
// choose the picture. A state answers to its own name and to the one of the four it is.

export type SketchPicture = { state: string; theme: string; png: Uint8Array };

// The background of the pictures, for a frame that is taller than they are.
const GROUND = { desktop: { light: '#fefdfd', dark: '#191919' }, phone: { light: '#f7f7f5', dark: '#191919' } };

export function sketchPage(app: string, kinds: Map<string, DesignState>, pictures: SketchPicture[]) {
  const ground = app === 'phone' ? GROUND.phone : GROUND.desktop;
  const without = DESIGN_STATES.filter((s) => ![...kinds.values()].includes(s));
  const shown = pictures.flatMap((p) =>
    [...new Set([p.state, kinds.get(p.state) ?? p.state])].map(
      (state) => `html[data-state="${state}"][data-theme="${p.theme}"] img[data-of="${p.state}-${p.theme}"]`,
    ),
  );
  const images = pictures.map(
    (p) =>
      `<img data-of="${p.state}-${p.theme}" alt="" src="data:image/png;base64,${Buffer.from(p.png).toString('base64')}">`,
  );
  return [
    '<!doctype html><html data-state="filled" data-theme="light"><head><meta charset="utf-8">',
    '<meta name="viewport" content="width=device-width">',
    `<meta name="sketch-app" content="${app}">`,
    without.length ? `<meta name="design-without" content="${without.join(',')}">` : '',
    `<style>html{background:${ground.light}}html[data-theme="dark"]{background:${ground.dark}}body{margin:0}img{display:none;width:100%}${shown.join(',')}{display:block}</style></head><body>`,
    ...images,
    '</body></html>',
  ].join('');
}
