import { split, next, disabledFor } from './bisect.js'
import assert from 'node:assert/strict'

// Pretend mod "m7" is the culprit among 20 mods, and a launch crashes when m7 is on.
const all = Array.from({ length: 20 }, (_, i) => 'm' + i)
let suspects = all
let rounds = 0
while (suspects.length > 1) {
  const off = new Set(disabledFor(suspects))
  const crashed = !off.has('m7')
  suspects = next(suspects, crashed)
  rounds++
}
assert.deepEqual(suspects, ['m7'])
assert.ok(rounds <= 5, 'twenty mods take five tests at most')
assert.deepEqual(split(['a']), { on: ['a'], off: [] })
assert.deepEqual(split(['a', 'b', 'c']), { on: ['a', 'b'], off: ['c'] })
// Every mod can be found.
for (const culprit of all) {
  let s = all
  while (s.length > 1) s = next(s, !new Set(disabledFor(s)).has(culprit))
  assert.equal(s[0], culprit)
}
console.log('bisect ok')
