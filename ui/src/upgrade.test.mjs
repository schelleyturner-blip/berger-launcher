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

import { blankStages, applyEvent, pct, stagesFrom, STAGE_NAMES } from './upgrade.js'
{
  assert.equal(STAGE_NAMES.length, 8)
  let st = blankStages(false)
  assert.equal(st[7].state, 'skipped')
  assert.equal(blankStages(true)[7].state, 'pending')
  st = applyEvent(st, { stage: 3, state: 'running', done: 2, total: 8, message: 'Sodium' })
  assert.deepEqual([st[3].state, pct(st[3]), st[3].message], ['running', 25, 'Sodium'])
  st = applyEvent(st, { stage: 3, state: 'done', done: 0, total: 0, message: '8 mods downloaded and checked.' })
  assert.deepEqual([st[3].state, pct(st[3])], ['done', null])
  st = applyEvent(st, { stage: 5, state: 'failed', done: 0, total: 0, message: 'The world backup was not verified.' })
  assert.equal(st[5].state, 'failed')
  st = applyEvent(st, { stage: 4, state: 'cancelled', done: 0, total: 0, message: 'Cancelled.' })
  assert.equal(st[4].state, 'pending', 'a cancelled stage waits to be resumed')
  assert.equal(applyEvent(st, { stage: 7, state: 'finished' }), st, 'the finished event changes no stage')
  assert.equal(applyEvent(st, { stage: 9, state: 'done' }), st)
  assert.equal(pct({ state: 'running', done: 5, total: 0 }), null)
  // A saved record that was left "running" by a crash shows as waiting, not as working.
  const back = stagesFrom([{ name: 'Preflight', state: 'done', message: 'Checked.' }, { name: 'Create Instance', state: 'running', message: '' }], false)
  assert.deepEqual([back[0].state, back[1].state, back[2].state], ['done', 'pending', 'pending'])
  console.log('upgrade run helpers ok')
}
