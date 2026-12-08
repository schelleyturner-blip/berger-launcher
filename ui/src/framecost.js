// Small pure helpers for the Frame Cost panel, kept apart so they can be tested without a browser.
// Tier 1 (tick cost, from a Spark profile) never says fps. Only the measured run does.

export const MAX_ISOLATE = 6

/** "12.3%" with one decimal, always. */
export const fmtShare = (n) => `${(Number.isFinite(n) ? n : 0).toFixed(1)}%`

/** Bar fill, clamped so a bad number can never overflow its track. */
export const barWidth = (n) => `${Math.min(100, Math.max(0, Number.isFinite(n) ? n : 0))}%`

export const fmtMs = (n) => `${(Number.isFinite(n) ? n : 0).toFixed(2)} ms`
export const fmtFps = (n) => (Number.isFinite(n) ? n.toFixed(1) : '0.0')
export const fmtCount = (n) => Number(n || 0).toLocaleString('en-US')

/** Biggest share first. Equal shares keep their order. */
export const sortRows = (rows) => rows.map((r, i) => [r, i]).sort((a, b) => b[0].share - a[0].share || a[1] - b[1]).map((x) => x[0])

/** Rows with a jar that can be switched off for the A/B pass, in the order the table shows them. */
export const testable = (rows) => sortRows(rows).filter((r) => r.file && r.file !== '')

/** The mods ticked at first: the biggest ones that have enough samples to mean something. */
export const defaultIsolate = (rows, n = 3) => testable(rows).filter((r) => r.confidence !== 'low').slice(0, Math.min(n, MAX_ISOLATE)).map((r) => r.file)

/** Add or remove one file from the chosen list without ever passing the limit. */
export function toggleIsolate(list, file) {
  if (list.includes(file)) return list.filter((f) => f !== file)
  return list.length >= MAX_ISOLATE ? list : [...list, file]
}

/** A Spark address or the bare code from it. The launcher checks again; this only decides whether to enable the button. */
export function looksLikeLink(text) {
  const t = String(text ?? '').trim()
  return /^(https?:\/\/)?(www\.)?spark\.lucko\.me\/[A-Za-z0-9]{6,24}(\?.*)?$/.test(t) || /^[A-Za-z0-9]{6,24}$/.test(t)
}

/** Whole game starts a measured run needs: the full pack, then one per mod taken out. */
export const startsFor = (isolate) => 1 + isolate.length

/** Read the footnote and the labels once so a test can check them. */
export const TICK_WORDS = {
  title: 'Tick cost',
  subtitle: 'Where the game spent its tick time, by mod',
  empty: 'No profile yet. In the game, run /spark profiler start, play for a minute, then /spark profiler stop and paste the link it gives you. You can also drop an exported file.',
  low: 'Low confidence',
  idle: 'Waiting time is not counted in these shares.',
  unmatched: 'Not matched to a mod'
}

/** Compare a measured run against the full pack. Positive gain means the pack was faster without the mod. */
export function changeText(iso) {
  if (iso.measure.status !== 'ok') return 'No number'
  const g = iso.gain_fps
  if (Math.abs(g) < 0.05) return 'No change'
  return `${g > 0 ? '+' : '−'}${Math.abs(g).toFixed(1)} fps without it`
}

/** Failed runs go last, then the biggest gain first. */
export const sortIsolations = (list) => [...list].sort((a, b) => (a.measure.status === 'ok' ? 0 : 1) - (b.measure.status === 'ok' ? 0 : 1) || b.gain_fps - a.gain_fps)

/** One line for the progress area from a "frame-cost-bench" event. */
export function benchLine(e) {
  if (!e) return ''
  const n = e.total ? ` (${e.done} of ${e.total})` : ''
  return `${e.message}${n}`
}
