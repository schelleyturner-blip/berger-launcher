import assert from 'node:assert'
import { presets, burgerRows, colorOf, GRID_W } from './burgers.js'

assert.ok(presets.length >= 6)
assert.equal(new Set(presets.map((p) => p.id)).size, presets.length, 'unique ids')
assert.equal(new Set(presets.map((p) => p.name)).size, presets.length, 'unique names')
for (const p of presets) {
  const rows = burgerRows(p.layers)
  for (const r of rows) {
    assert.equal(r.length, GRID_W, `${p.id}: every row is ${GRID_W} wide`)
    for (const ch of r) assert.ok(ch === '.' || colorOf(ch), `${p.id}: unknown colour ${ch}`)
  }
  // Starts with the bun and ends with the bun, and fits well inside a 16:9 picture.
  assert.ok(rows[0].includes('o') && rows.at(-1).includes('o'))
  assert.ok(rows.length >= 11 && rows.length <= 28, `${p.id}: ${rows.length} rows`)
  assert.ok(p.layers.every((l) => burgerRows([l]).length > burgerRows([]).length), `${p.id}: every layer is real`)
}
// Taller burgers really are taller, and an unknown layer is ignored.
assert.ok(burgerRows(['patty', 'patty']).length > burgerRows(['patty']).length)
assert.equal(burgerRows(['nonsense']).length, burgerRows([]).length)
// The look of the sesame top bun is there.
assert.ok(burgerRows([]).join('').includes('k'))
console.log('burgers ok,', presets.length, 'presets')
