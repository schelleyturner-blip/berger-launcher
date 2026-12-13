import assert from 'node:assert/strict'
import { makeSky, seeded, pool, pegasus, EGG_CHANCE } from './sky.js'

// Every constellation is well formed.
for (const m of [...pool, pegasus]) {
  assert.ok(m.stars.length >= 4, m.name)
  for (const [a, b] of m.lines) assert.ok(a !== b && m.stars[a] && m.stars[b], m.name + ' line')
  const seen = new Set()
  for (const [x, y] of m.stars) { const k = x + ',' + y; assert.ok(!seen.has(k), m.name + ' duplicate star'); seen.add(k) }
}
assert.ok(pool.length >= 12)
assert.equal(new Set(pool.map((m) => m.name)).size, pool.length)

let eggs = 0
const layouts = new Set()
for (let seed = 1; seed <= 400; seed++) {
  const { groups, dust } = makeSky(seeded(seed))
  assert.ok(groups.length >= 6 && groups.length <= 8, 'group count ' + groups.length)
  assert.equal(new Set(groups.map((g) => g.name)).size, groups.length, 'no repeats')
  assert.ok(groups.filter((g) => g.egg).length <= 1, 'one Pegasus at most')
  if (groups.some((g) => g.egg)) eggs++
  for (const g of groups) {
    assert.ok(g.x >= 0 && g.x < 100 && g.y >= 0 && g.y < 100, 'inside the window')
    assert.ok(g.scale >= 0.85 && g.scale <= 1.2 && Math.abs(g.rot) <= 25)
  }
  // One constellation to a cell: no two start closer than a cell apart on both axes.
  for (let i = 0; i < groups.length; i++) for (let j = i + 1; j < groups.length; j++) {
    const dx = Math.abs(groups[i].x - groups[j].x), dy = Math.abs(groups[i].y - groups[j].y)
    assert.ok(dx > 1 || dy > 1, 'groups do not stack')
  }
  assert.ok(dust.length >= 40 && dust.every(([x, y]) => x > 0 && x < 100 && y > 0 && y < 100))
  layouts.add(groups.map((g) => g.name + g.x.toFixed(1)).join('|'))
}
assert.ok(layouts.size > 390, 'the sky changes every time')
const rate = eggs / 400
assert.ok(rate > EGG_CHANCE - 0.07 && rate < EGG_CHANCE + 0.07, 'Pegasus is rare, got ' + rate)
console.log('sky ok, Pegasus in', eggs, 'of 400')
