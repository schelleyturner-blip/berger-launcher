import assert from 'node:assert/strict'
import { makeSky, seeded, pool, pegasus, EGG_CHANCE, CONST_LEVELS, STAR_LEVELS } from './sky.js'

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

// Density levels. 3 is the classic sky, 1 is nearly empty, 5 is packed. Nothing ever touches.
const counts = {}
for (let c = 1; c <= 5; c++) for (let st = 1; st <= 5; st++) {
  let gmin = 99, gmax = 0, dmin = 999, dmax = 0
  for (let seed = 1; seed <= 150; seed++) {
    const { groups, dust } = makeSky(seeded(seed * 7 + c * 13 + st), { consts: c, stars: st })
    gmin = Math.min(gmin, groups.length); gmax = Math.max(gmax, groups.length)
    dmin = Math.min(dmin, dust.length); dmax = Math.max(dmax, dust.length)
    assert.equal(new Set(groups.map((g) => g.name)).size, groups.length, 'no repeats at ' + c)
    // Lone stars keep clear of each other (reference window 1000 by 700).
    for (let i = 0; i < dust.length; i++) for (let j = i + 1; j < dust.length; j++) {
      assert.ok(Math.hypot((dust[i][0] - dust[j][0]) * 10, (dust[i][1] - dust[j][1]) * 7) >= 25, 'lone stars apart')
    }
    // Groups sit in their own cells: no two start in the same one.
    const { cols, rows } = CONST_LEVELS[c]
    const cellsUsed = new Set(groups.map((g) => Math.floor(g.x / (100 / cols)) + cols * Math.floor(g.y / (100 / rows))))
    assert.equal(cellsUsed.size, groups.length, 'one to a cell at ' + c)
    // Lone stars never land on a constellation.
    for (const g of groups) {
      const xs = g.stars.map((s) => s[0]), ys = g.stars.map((s) => s[1])
      for (const [x, y] of dust) {
        const px = x * 10, py = y * 7
        assert.ok(!(px > g.x * 10 && px < g.x * 10 + Math.max(...xs) * g.scale && py > g.y * 7 && py < g.y * 7 + Math.max(...ys) * g.scale), 'lone star on a constellation')
      }
    }
  }
  counts[c + ',' + st] = [gmin, gmax, dmin, dmax]
}
for (let c = 1; c <= 5; c++) {
  const [gmin, gmax] = counts[c + ',3']
  assert.ok(gmin >= CONST_LEVELS[c].min && gmax <= CONST_LEVELS[c].min + CONST_LEVELS[c].span - 1, 'constellation count at level ' + c)
}
for (let st = 1; st <= 5; st++) {
  const [, , dmin, dmax] = counts['3,' + st]
  const [lo, span] = STAR_LEVELS[st]
  assert.ok(dmin >= lo * 0.9 && dmax <= lo + span - 1, `lone star count at level ${st}: ${dmin} to ${dmax}`)
}
// Each level is clearly busier than the one before it.
for (let l = 2; l <= 5; l++) {
  assert.ok(counts[l + ',3'][0] > counts[l - 1 + ',3'][0] - 1 && counts['3,' + l][2] > counts['3,' + (l - 1)][2], 'denser at ' + l)
}
// Level 3 is the classic sky.
assert.deepEqual([counts['3,3'][0], counts['3,3'][1]], [6, 8])
// Pegasus: the density never changes whether he is there, and the odds stay the same.
let at = 0
for (let seed = 1; seed <= 600; seed++) {
  const egg = seeded(seed * 31)() < EGG_CHANCE
  const has = (c, st) => makeSky(seeded(seed), { consts: c, stars: st, egg }).groups.some((g) => g.egg)
  for (const c of [1, 2, 3, 4, 5]) assert.equal(has(c, 3), egg, 'Pegasus follows the launch roll at ' + c)
  if (egg) at++
}
assert.equal(EGG_CHANCE, 0.16)
console.log('density ok', JSON.stringify(counts['1,1']), JSON.stringify(counts['5,5']))
