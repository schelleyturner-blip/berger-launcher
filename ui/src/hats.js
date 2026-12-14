// The mascot's seasonal hats. Each is drawn on the same pixel grid as the mascot (22 wide, the top bun starts at y 0 and spans x 6 to 15).
// Negative y is above the bun. Colours are written out here so the hats do not depend on the mascot's own palette.

export const seasonOf = (month) => (month === 11 || month <= 1 ? 'winter' : month <= 4 ? 'spring' : month <= 7 ? 'summer' : 'autumn')

// at(x, y, text, colours): a row of pixels starting at x. A dot is empty.
const at = (x, y, text, colors) => [...text].map((ch, i) => (ch === '.' ? null : [x + i, y, colors[ch]])).filter(Boolean)
const flower = (cx, cy, petal, mid = '#f5c542') => [[cx, cy - 1, petal], [cx - 1, cy, petal], [cx + 1, cy, petal], [cx, cy + 1, petal], [cx, cy, mid]]
const unique = (pieces) => { const seen = new Map(); for (const p of pieces) seen.set(`${p[0]},${p[1]}`, p); return [...seen.values()] }

const HATS = {
  // A red Santa hat. The tip flops over to the right and ends in a white pompom, with a fluffy brim.
  winter: () => {
    const c = { w: '#f7f2e8', f: '#d9d0c0', r: '#d9382e', R: '#a82820' }
    return unique([
      ...at(10, -4, 'Rrrrr', c), ...at(9, -3, 'Rrrrrrrr', c), ...at(8, -2, 'Rrrrrrrrrrr', c), ...at(7, -1, 'RRrrrrrrrrrrr', c),
      ...at(17, 0, 'rrr', c), ...at(20, 0, 'ww', c), ...at(20, 1, 'ww', c),
      ...at(5, 0, 'wwwwwwwwwwww', c), ...at(5, 1, 'wfwwfwwfwwfw', c)
    ])
  },
  // A baby chick sitting on top: yellow, with a little tuft, black eyes, an orange beak and darker wings.
  spring: () => {
    const c = { y: '#ffd84a', w: '#f0b82e', e: '#2b1d14', o: '#f08a24' }
    return unique([
      ...at(10, -5, 'yy', c),
      ...at(9, -4, 'yyyy', c),
      ...at(8, -3, 'yeyyey', c),
      ...at(8, -2, 'yyooyy', c),
      ...at(7, -1, 'wyyyyyyw', c)
    ])
  },
  // A cowboy hat: tan crown with a dent in the top, a dark band, and a wide brim curled up at the ends.
  summer: () => {
    const c = { t: '#c9964f', T: '#b07f3c', d: '#7a4a22', s: '#8f6330' }
    return unique([
      ...at(8, -4, 'tt..tt', c),
      ...at(8, -3, 'tttttt', c), ...at(8, -2, 'tttttt', c),
      ...at(7, -1, 'dddddddd', c),
      ...at(2, -1, 'TT', c), ...at(18, -1, 'TT', c),
      ...at(3, 0, 'TTTTTTTTTTTTTTTT', c),
      ...at(5, 1, 'ssssssssssss', c)
    ])
  },
  // A pumpkin hat with a green stem and a few ridges.
  autumn: () => {
    const c = { o: '#e8731a', O: '#c85a0e', g: '#4f8a2a' }
    return unique([
      ...at(10, -4, 'gg', c), ...at(10, -3, 'g', c),
      ...at(8, -2, 'oOooOo', c), ...at(7, -1, 'ooOooOoo', c), ...at(6, 0, 'oooOooOooo', c), ...at(6, 1, 'oooOooOooo', c)
    ])
  }
}

/** The pieces to draw for a season, as [x, y, colour]. */
export const hatPieces = (season) => (HATS[season] ?? (() => []))()
export const seasons = Object.keys(HATS)
export const seasonNow = (d = new Date()) => seasonOf(d.getMonth())
export const hatName = { winter: 'Santa hat', spring: 'baby chick', summer: 'cowboy hat', autumn: 'pumpkin hat' }
