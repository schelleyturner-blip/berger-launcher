import assert from 'node:assert/strict'
import { wallLevels, wallStrength, wallSizes } from './wall.js'

for (const style of ['dithered', 'straight', 'diagonal']) {
  const lv = wallLevels(24, 15, style)
  assert.equal(lv.length, 24 * 15)
  assert.ok(lv.every((v) => Number.isInteger(v) && v >= 0 && v <= 5), style + ' levels in range')
  assert.ok(lv[0] <= lv[lv.length - 1], style + ' grows toward the far corner')
  assert.ok(new Set(lv).size >= 4, style + ' uses several shades')
}
// Straight bands: every pixel in a row is the same shade.
const s = wallLevels(24, 15, 'straight')
for (let y = 0; y < 15; y++) assert.equal(new Set(s.slice(y * 24, y * 24 + 24)).size, 1)
// Dithering mixes shades inside a row, bands do not.
const d = wallLevels(24, 15, 'dithered')
assert.ok([...Array(15).keys()].some((y) => new Set(d.slice(y * 24, y * 24 + 24)).size > 2))
// Contrast
assert.ok(wallStrength(30) < wallStrength(70) && wallStrength(70) < wallStrength(200))
assert.ok(wallStrength(0) > 0 && wallStrength(9999) <= 0.5)
assert.deepEqual(Object.values(wallSizes), [24, 48, 96])
console.log('wall ok')
