// Turns the play session log into the numbers the Timeline and the pack charts show.
// A session is { pack, name, start (seconds since 1970, UTC), secs }. Time is split across the hours it covers, so a long
// evening session counts toward every hour of that evening and toward the right day if it passes midnight.
// `offset` is the person's UTC offset in minutes. It is a parameter so tests do not depend on the machine they run on.

const HOUR = 3600
const DAY = 86400
export const localOffset = () => -new Date().getTimezoneOffset()

// Walks a session one hour (or less) at a time: [local day number, hour 0-23, weekday 0-6 with Sunday 0, seconds in this piece]
function spread(start, secs, offset, each) {
  let t = start
  const end = start + secs
  while (t < end) {
    const local = t + offset * 60
    const next = Math.min(end, t + (HOUR - (((local % HOUR) + HOUR) % HOUR)))
    const day = Math.floor(local / DAY)
    const hour = Math.floor((((local % DAY) + DAY) % DAY) / HOUR)
    each(day, hour, (((day + 4) % 7) + 7) % 7, next - t)
    t = next
  }
}

export function summarize(sessions, now = Math.floor(Date.now() / 1000), offset = localOffset()) {
  const out = { total: 0, count: sessions.length, longest: null, byPack: [], weekday: Array(7).fill(0), hour: Array(24).fill(0), days: {}, today: Math.floor((now + offset * 60) / DAY), first: null }
  const packs = new Map()
  for (const s of sessions) {
    if (!(s.secs > 0)) continue
    out.total += s.secs
    if (!out.longest || s.secs > out.longest.secs) out.longest = s
    if (out.first === null || s.start < out.first) out.first = s.start
    const p = packs.get(s.pack) ?? { id: s.pack, name: s.name, secs: 0, count: 0, last: 0 }
    p.secs += s.secs
    p.count++
    if (s.start >= p.last) { p.last = s.start; p.name = s.name }
    packs.set(s.pack, p)
    spread(s.start, s.secs, offset, (day, hour, wd, n) => {
      out.weekday[wd] += n
      out.hour[hour] += n
      out.days[day] = (out.days[day] ?? 0) + n
    })
  }
  out.byPack = [...packs.values()].sort((a, b) => b.secs - a.secs)
  const top = (arr) => (Math.max(...arr) > 0 ? arr.indexOf(Math.max(...arr)) : -1)
  out.busiestWeekday = top(out.weekday)
  out.busiestHour = top(out.hour)
  // Days in a row up to today (or up to yesterday, so a streak is not lost before the person has played today).
  let d = out.days[out.today] ? out.today : out.today - 1
  out.streak = 0
  while (out.days[d]) { out.streak++; d-- }
  return out
}

// Hours played on each of the last `n` days, oldest first.
export function lastDays(sum, n) {
  return Array.from({ length: n }, (_, i) => { const day = sum.today - (n - 1 - i); return { day, secs: sum.days[day] ?? 0 } })
}

// Hours played in each of the last `n` weeks (weeks end today), oldest first.
export function lastWeeks(sum, n) {
  return Array.from({ length: n }, (_, i) => {
    let secs = 0
    for (let k = 0; k < 7; k++) secs += sum.days[sum.today - (n - 1 - i) * 7 - k] ?? 0
    return { secs }
  })
}

export const forPack = (sessions, id) => sessions.filter((s) => s.pack === id)

export function hm(secs) {
  const m = Math.round(secs / 60)
  if (m < 60) return `${m} min`
  const h = Math.floor(m / 60)
  return m % 60 ? `${h} h ${m % 60} min` : `${h} h`
}
export const hourLabel = (h) => (h < 0 ? '' : `${h % 12 === 0 ? 12 : h % 12} ${h < 12 ? 'AM' : 'PM'}`)
export const dayNames = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday']
// A local day number back to a date for labels.
export const dayDate = (day) => new Date(day * DAY * 1000)
