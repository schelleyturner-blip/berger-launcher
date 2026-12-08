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

// ---- Running an upgrade ----

/** The eight stages, in the order Berger runs them. Must match the names the core sends. */
export const STAGE_NAMES = ['Preflight', 'Create Instance', 'Install Loader', 'Download Mods', 'Copy Assets', 'Backup & Copy Worlds', 'Verify & Health Check', 'Test Launch']

export const blankStages = (testLaunch) => STAGE_NAMES.map((name, i) => ({ name, state: i === 7 && !testLaunch ? 'skipped' : 'pending', message: i === 7 && !testLaunch ? 'Not requested.' : '', done: 0, total: 0 }))

/** Fold one "upgrade-run" event into the stage list. Returns a new list. */
export function applyEvent(stages, e) {
  if (e.stage == null || e.stage < 0 || e.stage > 7 || e.state === 'finished') return stages
  const state = { running: 'running', done: 'done', failed: 'failed', cancelled: 'pending' }[e.state]
  if (!state) return stages
  return stages.map((s, i) => (i === e.stage ? { ...s, state, message: e.message || s.message, done: e.state === 'done' ? 0 : (e.total ? e.done : s.done), total: e.state === 'done' ? 0 : e.total } : s))
}

/** 0 to 100 for a stage's bar, or null when the stage has no countable work. */
export const pct = (s) => (s.state === 'running' && s.total > 0 ? Math.min(100, Math.round((s.done / s.total) * 100)) : null)

/** Rebuild the stage list from a saved manifest-style list of {name,state,message}. */
export const stagesFrom = (rows, testLaunch) => blankStages(testLaunch).map((b, i) => (rows?.[i] ? { ...b, state: ({ running: 'pending' })[rows[i].state] ?? rows[i].state, message: rows[i].message || b.message } : b))

export const stateLabel = { pending: 'Waiting', running: 'Working', done: 'Done', skipped: 'Skipped', failed: 'Failed' }
export const stateDot = { pending: '', running: 'info', done: 'ok', skipped: '', failed: 'bad' }
