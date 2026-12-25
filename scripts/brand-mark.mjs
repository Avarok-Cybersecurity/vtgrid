// Generates assets/mark.svg and assets/mark-ondark.svg: a 3 x 3 grid of screen cells, some of them
// written, and the cursor cell in the accent. Colours from assets/palette.json.
// Usage: node scripts/brand-mark.mjs
import { readFileSync, writeFileSync } from 'node:fs';

export function loadPalette() {
  return JSON.parse(readFileSync(new URL('../assets/palette.json', import.meta.url), 'utf8'));
}

const SIZE = 16;
const GAP = 4;
const ORIGIN = 6;
// One string per row: '#' a written cell, '.' an empty cell (drawn faint), '@' the cursor.
const GRID = ['###', '##.', '#@.'];

function cell(col, row, kind, colours) {
  const x = ORIGIN + col * (SIZE + GAP);
  const y = ORIGIN + row * (SIZE + GAP);
  if (kind === '.') {
    return `<rect x="${x + 1.5}" y="${y + 1.5}" width="${SIZE - 3}" height="${SIZE - 3}" rx="3" fill="none" stroke="${colours.cell}" stroke-width="3" opacity="0.45"/>`;
  }
  const fill = kind === '@' ? colours.cursor : colours.cell;
  return `<rect x="${x}" y="${y}" width="${SIZE}" height="${SIZE}" rx="3.5" fill="${fill}"/>`;
}

export function markBody(colours) {
  return GRID.flatMap((line, row) => [...line].map((kind, col) => cell(col, row, kind, colours))).join('\n  ');
}

function markSvg(name, colours) {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" role="img" aria-label="${name}">
  <title>${name}</title>
  ${markBody(colours)}
</svg>
`;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const p = loadPalette();
  writeFileSync(new URL('../assets/mark.svg', import.meta.url), markSvg(p.name, p.mark.light));
  writeFileSync(new URL('../assets/mark-ondark.svg', import.meta.url), markSvg(p.name, p.mark.dark));
  console.log('wrote assets/mark.svg and assets/mark-ondark.svg');
}
