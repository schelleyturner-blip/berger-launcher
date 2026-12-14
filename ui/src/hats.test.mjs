import assert from 'node:assert'
import { seasonOf, hatPieces, seasons, hatName } from './hats.js'

// Months are 0 to 11. December, January and February are winter, and so on.
const by = Array.from({ length: 12 }, (_, m) => seasonOf(m))
assert.deepEqual(by, ['winter', 'winter', 'spring', 'spring', 'spring', 'summer', 'summer', 'summer', 'autumn', 'autumn', 'autumn', 'winter'])
assert.deepEqual(new Set(seasons), new Set(['winter', 'spring', 'summer', 'autumn']))
for (const s of seasons) {
  const p = hatPieces(s)
  assert.ok(p.length >= 15, `${s}: has pixels`)
  assert.ok(hatName[s])
  // Stays near the top of the mascot: inside the 22 wide grid, no lower than the top bun's first rows, and not too high.
  for (const [x, y, c] of p) {
    assert.ok(x >= 0 && x < 22, `${s}: x ${x}`)
    assert.ok(y >= -6 && y <= 2, `${s}: y ${y}`)
    assert.match(c, /^#[0-9a-f]{6}$/i, `${s}: colour ${c}`)
  }
  assert.equal(new Set(p.map(([x, y]) => `${x},${y}`)).size, p.length, `${s}: no pixel twice`)
}
assert.deepEqual(hatPieces('nonsense'), [])
console.log('hats ok')
