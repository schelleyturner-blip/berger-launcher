// The star map background. Each time Berger starts it lays the sky out again: a different handful of constellations,
// in different places, tilted and flipped a little, with new lone stars. Once in a while Pegasus flies through.
// Each star is [x, y, size]. Lines join stars by number.
export const pool = [
  { name: 'Lyra', stars: [[30, 8, 4], [12, 34, 3], [48, 34, 3], [16, 62, 3], [44, 62, 3]], lines: [[0, 1], [0, 2], [1, 2], [1, 3], [2, 4], [3, 4]] },
  { name: 'Orion', stars: [[6, 6, 3], [58, 12, 3], [26, 44, 3], [36, 46, 4], [46, 48, 3], [14, 86, 3], [66, 84, 4]], lines: [[0, 2], [1, 4], [2, 3], [3, 4], [2, 5], [4, 6]] },
  { name: 'Cassiopeia', stars: [[0, 22, 3], [22, 2, 3], [44, 20, 4], [66, 4, 3], [88, 24, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 4]] },
  { name: 'Big Dipper', stars: [[0, 8, 3], [22, 14, 3], [44, 22, 3], [62, 28, 4], [66, 50, 3], [98, 54, 3], [100, 30, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 4], [4, 5], [5, 6], [6, 3]] },
  { name: 'Cygnus', stars: [[40, 0, 3], [40, 34, 4], [40, 78, 3], [4, 26, 3], [80, 40, 3]], lines: [[0, 1], [1, 2], [3, 1], [1, 4]] },
  { name: 'Great Square', stars: [[0, 0, 3], [56, 6, 3], [54, 56, 3], [4, 52, 4], [92, 26, 3], [116, 8, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 0], [1, 4], [4, 5]] },
  { name: 'Leo', stars: [[6, 12, 3], [14, 30, 3], [26, 42, 3], [40, 46, 4], [70, 44, 3], [96, 58, 3], [78, 18, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 4], [4, 5], [4, 6], [6, 3]] },
  { name: 'Scorpius', stars: [[0, 0, 3], [12, 14, 3], [18, 32, 3], [28, 50, 3], [42, 62, 4], [60, 66, 3], [74, 58, 3], [80, 44, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 4], [4, 5], [5, 6], [6, 7]] },
  { name: 'Taurus', stars: [[0, 50, 3], [30, 36, 3], [52, 30, 4], [80, 10, 3], [70, 54, 3], [96, 70, 3]], lines: [[0, 1], [1, 2], [2, 3], [2, 4], [4, 5]] },
  { name: 'Aquila', stars: [[40, 0, 3], [44, 26, 4], [38, 50, 3], [10, 24, 3], [76, 20, 3], [44, 70, 3]], lines: [[0, 1], [1, 2], [3, 1], [1, 4], [2, 5]] },
  { name: 'Corona Borealis', stars: [[0, 40, 3], [14, 18, 3], [36, 6, 4], [60, 8, 3], [80, 22, 3], [92, 44, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 4], [4, 5]] },
  { name: 'Little Dipper', stars: [[0, 6, 4], [18, 14, 3], [34, 24, 3], [54, 32, 3], [52, 52, 3], [78, 54, 3], [78, 36, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 4], [4, 5], [5, 6], [6, 3]] },
  { name: 'Southern Cross', stars: [[30, 0, 4], [30, 70, 3], [0, 30, 3], [66, 38, 3], [42, 44, 2]], lines: [[0, 1], [2, 3]] },
  { name: 'Delphinus', stars: [[20, 0, 3], [44, 4, 3], [48, 28, 3], [22, 24, 3], [70, 50, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 0], [2, 4]] },
  { name: 'Sagittarius', stars: [[10, 30, 3], [34, 12, 3], [54, 24, 4], [58, 54, 3], [30, 60, 3], [80, 6, 3], [86, 44, 3]], lines: [[0, 1], [1, 2], [2, 3], [3, 4], [4, 0], [2, 5], [2, 6], [3, 6]] }
]

// The winged horse. Rare, and only one of him per sky.
export const pegasus = {
  name: 'Pegasus', egg: true,
  stars: [[40, 44, 4], [88, 42, 3], [86, 74, 3], [44, 76, 3], [24, 26, 3], [8, 30, 3], [4, 40, 2], [60, 8, 3], [86, 12, 3], [96, 96, 3], [48, 100, 3]],
  lines: [[0, 1], [1, 2], [2, 3], [3, 0], [0, 4], [4, 5], [5, 6], [0, 7], [7, 8], [8, 1], [2, 9], [3, 10]]
}

const COLS = 4
const ROWS = 3
export const EGG_CHANCE = 0.16

// A small seeded random number generator, so the layout can be tested.
export function seeded(seed) {
  let s = (seed >>> 0) % 2147483647 || 1
  return () => ((s = (s * 16807) % 2147483647) / 2147483647)
}

function shuffle(a, rnd) {
  const out = a.slice()
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(rnd() * (i + 1))
    ;[out[i], out[j]] = [out[j], out[i]]
  }
  return out
}

// Returns { groups, dust }. Positions are percent of the window, one constellation to a cell, so none touch.
export function makeSky(rnd = Math.random) {
  const cells = shuffle(Array.from({ length: COLS * ROWS }, (_, i) => i), rnd)
  const count = 6 + Math.floor(rnd() * 3)
  const egg = rnd() < EGG_CHANCE
  const picks = shuffle(pool, rnd).slice(0, egg ? count - 1 : count)
  if (egg) picks.splice(Math.floor(rnd() * (picks.length + 1)), 0, pegasus)
  const groups = picks.map((m, i) => {
    const cell = cells[i]
    const cw = 100 / COLS
    const ch = 100 / ROWS
    const xs = m.stars.map((s) => s[0])
    const ys = m.stars.map((s) => s[1])
    const w = Math.max(...xs) - Math.min(...xs)
    const h = Math.max(...ys) - Math.min(...ys)
    return {
      name: m.name,
      egg: !!m.egg,
      stars: m.stars,
      lines: m.lines,
      // Somewhere inside its cell, leaving a margin so groups stay apart.
      x: (cell % COLS) * cw + 2 + rnd() * (cw - 9),
      y: Math.floor(cell / COLS) * ch + 3 + rnd() * (ch - 18),
      cx: Math.min(...xs) + w / 2,
      cy: Math.min(...ys) + h / 2,
      rot: Math.round((rnd() * 50 - 25) * 10) / 10,
      flip: rnd() < 0.5 ? -1 : 1,
      scale: Math.round((0.85 + rnd() * 0.35) * 100) / 100
    }
  })
  const dust = Array.from({ length: 40 + Math.floor(rnd() * 16) }, () => [rnd() * 98 + 1, rnd() * 96 + 2, rnd() < 0.2 ? 3 : 2])
  return { groups, dust }
}
