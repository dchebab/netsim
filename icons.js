// icons.js: original inline-SVG device icons (classic network-diagram symbols), drawn in a 64x64 box centered on 0,0.
// Colors come from CSS variables so they adapt to light/dark. Classes: b=blue body, bt=lighter top, w=white arrows,
// h=host body, scr=screen, s=outline stroke.
const pair = (cx) => `M${cx - 8} -3H${cx + 8}M${cx + 4} -6 ${cx + 8} -3 ${cx + 4} 0M${cx + 8} 4H${cx - 8}M${cx - 4} 1 ${cx - 8} 4 ${cx - 4} 7`;
const cross = (cy, sx = 1) => `M-15 ${cy}H15M-11 ${cy - 3 * sx} -15 ${cy} -11 ${cy + 3 * sx}M11 ${cy - 3 * sx} 15 ${cy} 11 ${cy + 3 * sx}M0 ${cy - 8 * sx}V${cy + 8 * sx}M-3 ${cy - 4 * sx} 0 ${cy - 8 * sx} 3 ${cy - 4 * sx}M-3 ${cy + 4 * sx} 0 ${cy + 8 * sx} 3 ${cy + 4 * sx}`;
export const ICONS = {
  router: `<path class="b" d="M-26-4V10C-26 24 26 24 26 10V-4Z"/><ellipse class="b bt" cx="0" cy="-4" rx="26" ry="13"/><path class="w" d="M-15-4H15M-11-8-15-4-11 0M11-8 15-4 11 0M0-11V3M-3-7 0-11 3-7M-3-1 0 3 3-1" transform="scale(.9 .9) translate(0 -1)"/>`,
  switch: `<rect class="b" x="-28" y="-13" width="56" height="26" rx="4"/><path class="w" d="${pair(-14)}${pair(14)}"/>`,
  l3switch: `<rect class="b" x="-28" y="-17" width="56" height="34" rx="4"/><path class="w" d="${cross(-3)}" transform="scale(.9) translate(0 -1)"/><path class="w" d="M-22 11H22" opacity=".6" stroke-dasharray="3 3"/>`,
  pc: `<rect class="h" x="-27" y="-22" width="34" height="26" rx="2.5"/><rect class="scr" x="-23" y="-18" width="26" height="18" rx="1"/><path class="h" d="M-14 4H-6V9H-14Z"/><rect class="h" x="-20" y="9" width="20" height="4" rx="1.5"/><rect class="h" x="11" y="-24" width="16" height="40" rx="2.5"/><path class="s" d="M15-18H23M15-14H23"/><circle class="s" cx="19" cy="9" r="2"/>`,
  laptop: `<rect class="h" x="-20" y="-22" width="40" height="28" rx="3"/><rect class="scr" x="-16" y="-18" width="32" height="20" rx="1"/><path class="h" d="M-28 11H28L23 21H-23Z"/><path class="s" d="M-12 15H12"/>`,
  server: `<rect class="h" x="-15" y="-28" width="30" height="56" rx="3"/><path class="s" d="M-10-20H10M-10-14H10M-10-8H10"/><circle class="s" cx="0" cy="14" r="4"/><circle class="a" cx="-9" cy="22" r="1.8"/>`,
};

export const KINDS = {
  router: { model: '2911', label: '2911' },
  switch: { model: '2960', label: '2960' },
  l3switch: { model: '3560', label: '3560' },
  pc: { model: 'PC', label: 'PC' },
  laptop: { model: 'Laptop', label: 'Laptop' },
  server: { model: 'Server', label: 'Server' },
};
export const isHost = (kind) => kind === 'pc' || kind === 'laptop' || kind === 'server';

export function iconSvg(kind, px = 40) {
  return `<svg class="icon" width="${px}" height="${px}" viewBox="-32 -32 64 64" aria-hidden="true">${ICONS[kind] || ''}</svg>`;
}

// Category / cable glyphs for the palette (also original).
export const GLYPHS = {
  routers: iconSvg('router', 30), switches: iconSvg('switch', 30), end: iconSvg('pc', 30),
  conn: `<svg class="icon" width="30" height="30" viewBox="-32 -32 64 64" aria-hidden="true"><path class="s" d="M-24 20 -6 20 6 -20 24 -20"/><path class="a" d="M2-28-10 4H0L-4 28 12-8H2Z"/></svg>`,
  auto: `<svg class="icon" width="34" height="34" viewBox="-32 -32 64 64" aria-hidden="true"><path class="a" d="M6-28-14 4H-2L-6 28 14-8H4Z"/></svg>`,
  straight: `<svg class="icon" width="34" height="34" viewBox="-32 -32 64 64" aria-hidden="true"><path class="cab" d="M-26 24 26-24"/></svg>`,
  cross: `<svg class="icon" width="34" height="34" viewBox="-32 -32 64 64" aria-hidden="true"><path class="cab" stroke-dasharray="7 5" d="M-26 24 26-24"/></svg>`,
  console: `<svg class="icon" width="34" height="34" viewBox="-32 -32 64 64" aria-hidden="true"><path class="cab console" d="M-26 24 26-24"/></svg>`,
};
