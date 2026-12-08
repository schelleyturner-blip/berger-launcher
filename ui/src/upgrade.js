// Small pure helpers for the Upgrade Center, kept apart so they can be tested without a browser.

/** True when Minecraft version `a` is newer than `b`. Anything with a letter in it (a snapshot) is never newer. */
export function newer(a, b) {
  const parse = (v) => (/^\d+(\.\d+)*$/.test(v) ? v.split('.').map(Number) : null)
  const [x, y] = [parse(a), parse(b)]
  if (!x || !y) return false
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0)
    if (d) return d > 0
  }
  return false
}

/** Mods that need a decision or a look: everything except plain Ready and bundled ones. */
export const needsLook = (m) => !['ready', 'unchanged'].includes(m.verdict)

/** The worst level in a list, for the dot on a section header. */
export function worst(levels) {
  for (const l of ['problem', 'caution', 'unchecked']) if (levels.includes(l)) return l
  return 'ready'
}

export const verdictDot = { ready: 'ok', replaced: 'info', added: 'info', unchanged: '', beta: 'warn', no_target: 'bad' }
export const levelDot = { ready: 'ok', caution: 'warn', problem: 'bad', unchecked: '' }
export const verdictLabel = { ready: 'Ready', replaced: 'Replaced', added: 'Added', unchanged: 'Unchanged', beta: 'Beta only', no_target: 'No target' }
export const levelLabel = { ready: 'Ready', caution: 'Caution', problem: 'Problem', unchecked: 'Not checked' }
