// Pixel burger covers for packs. Each one is built from layers, the way a burger is, then drawn big on a plain colour.
// These are Berger's own drawings. A layer is a row pattern, two pixels tall, centred in a 22 wide grid.

const W = 22
const COLORS = {
  o: '#8a5a33', b: '#d9923a', k: '#f6d79a', // bun outline, bun, sesame
  l: '#6fae3b', L: '#4f8a2a', // lettuce
  y: '#f5c542', // cheese
  q: '#6b3a1e', // patty
  r: '#d9482e', // tomato
  c: '#b8323a', // bacon
  g: '#9bbf3a', // pickle
  p: '#8a4fa3', // onion
  w: '#f4ead8', // egg white / sauce
  s: '#e8a33d' // sauce
}
const pad = (n, s) => '.'.repeat(n) + s + '.'.repeat(W - n - s.length)
const row = (n, ch, outline = '') => pad(n, outline + ch.repeat(W - 2 * n - 2 * outline.length) + outline)

const top = [pad(6, 'o'.repeat(10)), pad(4, 'oo' + 'b'.repeat(10) + 'oo'), pad(3, 'o' + 'b'.repeat(14) + 'o'), pad(2, 'o' + 'b'.repeat(16) + 'o'), pad(2, 'o' + 'b'.repeat(16) + 'o'), pad(2, 'o' + 'b'.repeat(16) + 'o')]
const bottom = [pad(2, 'o' + 'b'.repeat(16) + 'o'), pad(3, 'o' + 'b'.repeat(14) + 'o'), pad(4, 'o'.repeat(14))]
const flat = (ch, n = 1, height = 2) => Array.from({ length: height }, () => row(n, ch))
const wavy = (a, b) => [row(1, a), pad(1, [...Array(20)].map((_, i) => (i % 2 ? b : a)).join(''))]

const LAYERS = {
  lettuce: () => wavy('l', 'L'),
  cheese: () => [row(2, 'y'), pad(2, 'y'.repeat(18))],
  patty: () => [pad(2, 'o' + 'q'.repeat(16) + 'o'), pad(2, 'o' + 'q'.repeat(16) + 'o')],
  tomato: () => [pad(2, 'o' + 'r'.repeat(16) + 'o')],
  bacon: () => [pad(1, 'c'.repeat(20)), pad(1, [...Array(20)].map((_, i) => (i % 4 < 2 ? 'c' : 'o')).join(''))],
  pickle: () => [pad(2, 'g'.repeat(18))],
  onion: () => [pad(2, 'p'.repeat(18))],
  egg: () => [pad(2, 'w'.repeat(18)), pad(5, 'w'.repeat(5) + 'y'.repeat(4) + 'w'.repeat(3))],
  sauce: () => [pad(3, 's'.repeat(16))]
}

// Sesame seeds on the top bun.
function seeded(rows) {
  const g = rows.map((r) => [...r])
  for (const [x, y] of [[5, 2], [10, 2], [16, 2], [8, 1], [12, 1], [4, 4], [17, 4], [7, 5], [14, 5], [10, 4]]) if (g[y]?.[x] === 'b') g[y][x] = 'k'
  return g.map((r) => r.join(''))
}

// Presets: name, background colours, and the layers from the top bun down.
export const presets = [
  { id: 'classic', name: 'Classic', bg: ['#2f4a3a', '#243a2d'], layers: ['lettuce', 'tomato', 'patty'] },
  { id: 'cheese', name: 'Cheeseburger', bg: ['#4a3a24', '#3a2d1b'], layers: ['lettuce', 'cheese', 'patty'] },
  { id: 'double', name: 'Double', bg: ['#4a2a2a', '#3a2020'], layers: ['lettuce', 'cheese', 'patty', 'cheese', 'patty'] },
  { id: 'bacon', name: 'Bacon', bg: ['#3a2a4a', '#2d2038'], layers: ['lettuce', 'bacon', 'cheese', 'patty'] },
  { id: 'veggie', name: 'Garden', bg: ['#23403f', '#1b3231'], layers: ['lettuce', 'tomato', 'onion', 'pickle', 'lettuce'] },
  { id: 'egg', name: 'Brunch', bg: ['#3b4560', '#2e374d'], layers: ['sauce', 'egg', 'bacon', 'patty'] }
]

// The burger as rows of characters, top bun first. Layers that are not known are skipped.
export function burgerRows(layers) {
  const rows = [...seeded(top)]
  for (const l of layers) if (LAYERS[l]) rows.push(...LAYERS[l]())
  rows.push(...bottom)
  return rows
}

export const colorOf = (ch) => COLORS[ch] ?? null

// Draws a preset as a 16:9 picture and returns it as a PNG data URL. Needs a browser. `scale` is how many pixels each burger pixel gets.
export function renderPreset(preset, scale = 12, width = 640, height = 360) {
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const g = canvas.getContext('2d')
  g.fillStyle = preset.bg[0]
  g.fillRect(0, 0, width, height)
  // A soft lower half, drawn as flat blocks to keep the pixel look.
  g.fillStyle = preset.bg[1]
  g.fillRect(0, Math.round(height * 0.72), width, height)
  const rows = burgerRows(preset.layers)
  const ox = Math.round((width - W * scale) / 2)
  const oy = Math.round((height - rows.length * scale) / 2) - scale
  rows.forEach((r, y) => [...r].forEach((ch, x) => { const c = colorOf(ch); if (c) { g.fillStyle = c; g.fillRect(ox + x * scale, oy + y * scale, scale, scale) } }))
  // A flat plate under it.
  g.fillStyle = '#f4ead8'
  g.fillRect(ox - scale * 2, oy + rows.length * scale, (W + 4) * scale, scale)
  g.fillStyle = '#cdbf9f'
  g.fillRect(ox - scale * 2, oy + rows.length * scale + scale, (W + 4) * scale, Math.round(scale / 2))
  return canvas.toDataURL('image/png')
}
export const GRID_W = W
