import assert from 'node:assert'
import { summarize, lastDays, lastWeeks, forPack, hm, hourLabel } from './stats.js'

// 2026-12-13 is a Sunday. 20:00 UTC on that day.
const sun20 = Date.UTC(2026, 11, 13, 20) / 1000
const s = (pack, start, secs) => ({ pack, name: pack.toUpperCase(), start, secs })

// A 3 hour session starting at 20:00 UTC counts one hour each toward 20, 21, 22.
let r = summarize([s('a', sun20, 3 * 3600)], sun20 + 5 * 3600, 0)
assert.equal(r.total, 10800)
assert.deepEqual([r.hour[19], r.hour[20], r.hour[21], r.hour[22], r.hour[23]], [0, 3600, 3600, 3600, 0])
assert.equal(r.busiestWeekday, 0, 'Sunday')

// Past midnight, the time lands on the next day and the next weekday.
r = summarize([s('a', sun20, 6 * 3600)], sun20 + 7 * 3600, 0)
assert.equal(r.weekday[0], 4 * 3600)
assert.equal(r.weekday[1], 2 * 3600)
assert.equal(Object.keys(r.days).length, 2)

// The person's timezone moves it: at UTC-8, 20:00 UTC is noon the same day, and 03:00 UTC is 7 PM the day before.
r = summarize([s('a', sun20, 3600)], sun20 + 3600, -480)
assert.equal(r.hour[12], 3600)
r = summarize([s('a', Date.UTC(2026, 11, 14, 3) / 1000, 3600)], Date.UTC(2026, 11, 14, 5) / 1000, -480)
assert.equal(r.hour[19], 3600)
assert.equal(r.busiestWeekday, 0, 'still Sunday for them')

// Per pack totals sort biggest first, the longest session is found, and a rename uses the newest name.
const list = [s('a', sun20, 3600), s('b', sun20 + 86400, 7200), { ...s('a', sun20 + 2 * 86400, 600), name: 'Renamed' }]
r = summarize(list, sun20 + 3 * 86400, 0)
assert.deepEqual(r.byPack.map((p) => [p.id, p.secs, p.count]), [['b', 7200, 1], ['a', 4200, 2]])
assert.equal(r.byPack[1].name, 'Renamed')
assert.equal(r.longest.pack, 'b')
assert.deepEqual(forPack(list, 'a').length, 2)

// A streak counts days in a row, and is not lost just because today has not been played yet.
const day = (n) => sun20 + n * 86400
r = summarize([s('a', day(0), 600), s('a', day(1), 600), s('a', day(2), 600)], day(3), 0)
assert.equal(r.streak, 3)
r = summarize([s('a', day(0), 600), s('a', day(2), 600)], day(2) + 3600, 0)
assert.equal(r.streak, 1)
r = summarize([s('a', day(0), 600)], day(5), 0)
assert.equal(r.streak, 0)

// Charts have the right shape and add up.
r = summarize([s('a', day(0), 3600), s('a', day(-8), 1800)], day(0) + 7200, 0)
assert.equal(lastDays(r, 30).length, 30)
assert.equal(lastDays(r, 30).at(-1).secs, 3600)
const w = lastWeeks(r, 4)
assert.equal(w.length, 4)
assert.equal(w.at(-1).secs, 3600)
assert.equal(w.reduce((n, x) => n + x.secs, 0), 3600 + 1800)

// Nothing played: no crash, no fake "busiest" times.
r = summarize([], day(0), 0)
assert.equal(r.total, 0); assert.equal(r.busiestHour, -1); assert.equal(r.longest, null); assert.equal(r.streak, 0)

assert.equal(hm(30), '1 min'); assert.equal(hm(3600), '1 h'); assert.equal(hm(5400), '1 h 30 min')
assert.equal(hourLabel(0), '12 AM'); assert.equal(hourLabel(13), '1 PM'); assert.equal(hourLabel(-1), '')
console.log('stats ok')
