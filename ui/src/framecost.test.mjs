import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { fmtShare, barWidth, fmtMs, sortRows, testable, defaultIsolate, toggleIsolate, looksLikeLink, startsFor, TICK_WORDS, changeText, sortIsolations, benchLine, MAX_ISOLATE } from './framecost.js'

assert.equal(fmtShare(12.34), '12.3%')
assert.equal(fmtShare(0), '0.0%')
assert.equal(fmtShare(NaN), '0.0%')
assert.equal(barWidth(140), '100%')
assert.equal(barWidth(-3), '0%')
assert.equal(barWidth(NaN), '0%')
assert.equal(barWidth(33.3), '33.3%')
assert.equal(fmtMs(8.123), '8.12 ms')

const rows = [
  { id: 'a', share: 10, file: 'a.jar', confidence: 'ok' },
  { id: 'b', share: 40, file: 'b.jar', confidence: 'low' },
  { id: 'c', share: 25, file: 'c.jar', confidence: 'ok' },
  { id: 'mc', share: 20, file: '', confidence: 'ok' },
  { id: 'd', share: 10, file: 'd.jar', confidence: 'ok' }
]
assert.deepEqual(sortRows(rows).map((r) => r.id), ['b', 'c', 'mc', 'a', 'd'], 'biggest first, ties keep their order')
assert.deepEqual(testable(rows).map((r) => r.id), ['b', 'c', 'a', 'd'], 'a row with no jar cannot be switched off')
assert.deepEqual(defaultIsolate(rows), ['c.jar', 'a.jar', 'd.jar'], 'a low confidence mod is not ticked for you')
assert.deepEqual(defaultIsolate(rows, 99).length, 3, 'only three ticked at first, however many are asked for')

let list = []
for (let i = 0; i < 10; i++) list = toggleIsolate(list, `m${i}.jar`)
assert.equal(list.length, MAX_ISOLATE, 'never more than six')
assert.deepEqual(toggleIsolate(['x.jar', 'y.jar'], 'x.jar'), ['y.jar'])

assert.equal(looksLikeLink('https://spark.lucko.me/AbC123xyz'), true)
assert.equal(looksLikeLink('spark.lucko.me/AbC123xyz'), true)
assert.equal(looksLikeLink('AbC123xyz'), true)
assert.equal(looksLikeLink('https://evil.example/AbC123xyz'), false)
assert.equal(looksLikeLink('https://spark.lucko.me.evil.example/AbC123xyz'), false)
assert.equal(looksLikeLink('abc'), false)
assert.equal(looksLikeLink(''), false)
assert.equal(startsFor([]), 1)
assert.equal(startsFor(['a', 'b']), 3)

// Tick cost never says fps. This checks the words in the helper and the Tier 1 part of the panel.
for (const [k, v] of Object.entries(TICK_WORDS)) assert.doesNotMatch(v, /fps|frames per second/i, k)
const panel = readFileSync(new URL('./FrameCost.svelte', import.meta.url), 'utf8')
const tick = panel.slice(panel.indexOf('<!-- tick:start -->'), panel.indexOf('<!-- tick:end -->'))
assert.ok(tick.length > 500, 'found the Tier 1 part of the panel')
assert.doesNotMatch(tick, /fps|frames per second/i, 'the Tier 1 section never uses fps')
const measured = panel.slice(panel.indexOf('<!-- measured:start -->'), panel.indexOf('<!-- measured:end -->'))
assert.match(measured, /measured fps/i, 'the measured section says so')

assert.equal(changeText({ measure: { status: 'failed' }, gain_fps: 0 }), 'No number')
assert.equal(changeText({ measure: { status: 'ok' }, gain_fps: 0.01 }), 'No change')
assert.equal(changeText({ measure: { status: 'ok' }, gain_fps: 31.24 }), '+31.2 fps without it')
assert.equal(changeText({ measure: { status: 'ok' }, gain_fps: -4 }), '−4.0 fps without it')
const iso = [
  { file: 'a', measure: { status: 'failed' }, gain_fps: 0 },
  { file: 'b', measure: { status: 'ok' }, gain_fps: 3 },
  { file: 'c', measure: { status: 'ok' }, gain_fps: 30 }
]
assert.deepEqual(sortIsolations(iso).map((i) => i.file), ['c', 'b', 'a'])
assert.equal(benchLine({ message: 'Measuring the full pack', done: 1, total: 3 }), 'Measuring the full pack (1 of 3)')
assert.equal(benchLine({ message: 'Cleaning up', done: 0, total: 0 }), 'Cleaning up')
assert.equal(benchLine(null), '')
console.log('framecost helpers ok')
