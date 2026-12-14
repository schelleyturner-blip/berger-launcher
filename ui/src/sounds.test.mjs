import assert from 'node:assert'
import { SOUNDS, kindOf } from './sounds.js'

const el = (o = {}) => ({ classList: { contains: (c) => (o.cls ?? []).includes(c) }, getAttribute: (a) => o[a] ?? null, type: o.type, parentElement: o.parent ? { classList: { contains: (c) => o.parent.includes(c) } } : null })
assert.equal(kindOf(el()), 'click')
assert.equal(kindOf(el({ cls: ['btn', 'primary'] })), 'primary')
assert.equal(kindOf(el({ cls: ['btn', 'bad'] })), 'danger')
assert.equal(kindOf(el({ role: 'switch' })), 'toggle')
assert.equal(kindOf(el({ type: 'checkbox' })), 'toggle')
assert.equal(kindOf(el({ parent: ['tabs'] })), 'tab')
// Danger wins over everything else, so a red button always sounds like a warning.
assert.equal(kindOf(el({ cls: ['primary', 'bad'] })), 'danger')
// Every sound is short and quiet, so none of them can be annoying or loud.
for (const [k, s] of Object.entries(SOUNDS)) {
  assert.ok(s.len <= 0.08, `${k} is short`)
  assert.ok(s.gain <= 0.05, `${k} is quiet`)
  assert.ok(s.notes.length >= 1 && s.notes.length <= 2 && s.notes.every((n) => n > 150 && n < 2000), `${k} notes`)
}
console.log('sounds ok')
