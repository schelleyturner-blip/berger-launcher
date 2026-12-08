import assert from 'node:assert/strict'
import { newer, needsLook, worst } from './upgrade.js'

assert.equal(newer('1.21.4', '1.21.1'), true)
assert.equal(newer('1.21.1', '1.21.1'), false)
assert.equal(newer('1.20.1', '1.21.1'), false)
assert.equal(newer('1.21', '1.20.6'), true)
assert.equal(newer('1.21.0', '1.21'), false)
assert.equal(newer('26.1', '1.21.11'), true, 'the 26.x numbering is newer than 1.x')
assert.equal(newer('1.9', '1.10'), false, 'compared as numbers, not text')
assert.equal(newer('24w14a', '1.20.1'), false)
assert.equal(newer('1.21.4-pre1', '1.21.1'), false)

assert.equal(needsLook({ verdict: 'ready' }), false)
assert.equal(needsLook({ verdict: 'unchanged' }), false)
for (const v of ['replaced', 'added', 'beta', 'no_target']) assert.equal(needsLook({ verdict: v }), true)

assert.equal(worst([]), 'ready')
assert.equal(worst(['ready', 'caution']), 'caution')
assert.equal(worst(['caution', 'problem', 'unchecked']), 'problem')
assert.equal(worst(['ready', 'unchecked']), 'unchecked')
console.log('upgrade helpers ok')
