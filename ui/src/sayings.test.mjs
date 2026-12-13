import { sayings, total, pick, faceFor } from './sayings.js'
import assert from 'node:assert'

assert.ok(total >= 100, `need 100 or more lines, have ${total}`)
const all = Object.values(sayings).flat()
assert.equal(new Set(all).size, all.length, 'every line is different')
for (const l of all) {
  assert.ok(!/[—–]/.test(l), `no dashes: ${l}`)
  assert.ok(!/ {2}/.test(l) && l === l.trim(), `tidy spacing: ${l}`)
  assert.ok(l.length <= 110, `short enough to read at a glance: ${l}`)
}
// The name goes in, and no braces are left over.
for (const k of Object.keys(sayings)) for (let i = 0; i < 60; i++) { const s = pick(k, 'Turner'); assert.ok(s && !s.includes('{'), `${k}: ${s}`) }
// Nobody signed in still gets a friendly line.
assert.ok(pick('hello').length > 0)
// The same joke does not come twice in a row.
let last = ''
for (let i = 0; i < 200; i++) { const j = pick('joke', 'x'); assert.notEqual(j, last); last = j }
// Hellos follow the time of day: a late night hello comes from the late list or the any time list.
for (let i = 0; i < 80; i++) { const h = pick('hello', 'Sam', 2); assert.ok(!/Morning|Rise and shine/.test(h), h) }
assert.ok(faceFor('angry') === 'angry' && faceFor('nothing'))
console.log('sayings ok,', total, 'lines')
