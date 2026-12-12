import { call, listen } from './lib.js'

// Game download progress per pack id, fed by the "install-progress" event from Rust.
export const installs = $state({})
export function watchInstalls() {
  listen('install-progress', (e) => (installs[e.id] = e))
}

// One small message at the bottom right.
export const toast = $state({ text: '', bad: false })
let timer
export function say(text, bad = false) {
  toast.text = text
  toast.bad = bad
  clearTimeout(timer)
  timer = setTimeout(() => (toast.text = ''), bad ? 8000 : 4000)
}

// Games that are running, and the last lines each one printed.
export const games = $state({ running: {}, lines: {} })
export function watchGames() {
  call('running_games').then((ids) => (ids ?? []).forEach((id) => (games.running[id] = true)))
  listen('game-started', (id) => {
    games.running[id] = true
    games.lines[id] = []
  })
  listen('game-log', ({ id, line }) => {
    const l = (games.lines[id] ??= [])
    l.push(line)
    if (l.length > 500) l.splice(0, l.length - 500)
  })
  listen('game-exit', ({ id, code }) => {
    games.running[id] = false
    if (code) say(`The game closed with code ${code}. Check the Logs tab.`, true)
  })
}

// Signed-in accounts.
export const accounts = $state({ list: [] })
export async function loadAccounts() {
  accounts.list = (await call('list_accounts').catch(() => [])) ?? []
}
export const activeAccount = () => accounts.list.find((a) => a.active) ?? accounts.list[0]

// Start a pack's game. If nobody is signed in, send the person to sign in.
// `target` opens a world or server as the game starts: { kind: 'world' | 'server', name }.
export async function play(pack, needAccount, target = null) {
  const a = activeAccount()
  if (!a) {
    say('Sign in with Microsoft first.', true)
    needAccount?.()
    return
  }
  try {
    await call('launch', { id: pack.id, account: a.id, target })
  } catch (e) {
    say(String(e), true)
  }
}

// Covers: the picture for each pack, loaded once and kept. `loadCover(pack, true)` reloads after a change.
export const covers = $state({})
export async function loadCover(p, force = false) {
  if (!p.cover) { covers[p.id] = null; return }
  if (covers[p.id] && !force) return
  covers[p.id] = (await call('cover_data', { id: p.id }).catch(() => null)) ?? null
}
// Set while someone is choosing a cover, so a dropped picture becomes the cover instead of a pack file.
export const ui = $state({ coverDrop: false, frameDrop: false, appUpdate: false })

// Update notices. Mod updates in your packs, and a newer Berger version. Both can be turned off in Settings.
export const notes = $state({ items: [], open: false })
const asked = new Set()
let dismissed = new Set()
try { dismissed = new Set(JSON.parse(localStorage.getItem('berger-dismissed') || '[]')) } catch {}
const keep = () => { try { localStorage.setItem('berger-dismissed', JSON.stringify([...dismissed].slice(-200))) } catch {} }

export async function checkUpdates() {
  const items = []
  try {
    for (const p of (await call('scan_updates')) ?? []) {
      const n = p.updates.length
      items.push({ key: `mods:${p.id}:${p.updates.map((u) => u.version_id).sort().join(',')}`, kind: 'mods', pack: p.id, title: `${n} mod ${n === 1 ? 'update' : 'updates'} in ${p.name}`, detail: p.updates.map((u) => `${u.title} ${u.from} to ${u.to}`).join(', ') })
    }
  } catch {}
  try {
    await call('check_accounts')
    await loadAccounts()
    for (const a of accounts.list.filter((x) => x.needs_signin)) items.push({ key: `signin:${a.id}`, kind: 'signin', title: `${a.name} needs to sign in again`, detail: 'Microsoft did not accept the saved sign-in. Nothing else was lost.' })
  } catch {}
  try {
    const a = await call('app_update')
    if (a) items.push({ key: `app:${a.version}`, kind: 'app', title: `Berger ${a.version} is out`, detail: 'A newer version of the launcher is ready to install.', url: a.url })
  } catch {}
  const live = items.filter((i) => !dismissed.has(i.key))
  notes.items = live
  const fresh = live.filter((i) => !asked.has(i.key))
  fresh.forEach((i) => asked.add(i.key))
  if (fresh.length) say(fresh.length === 1 ? fresh[0].title : `${fresh.length} updates are waiting. Check the bell.`)
}
export function dismiss(item) {
  dismissed.add(item.key)
  keep()
  notes.items = notes.items.filter((i) => i.key !== item.key)
}

// What the shell shows around the screens: mod counts per pack, the disk summary, and the actions in the top bar.
export const shell = $state({ counts: {}, summary: null })
export async function loadShell(withSummary = true) {
  shell.counts = (await call('pack_counts').catch(() => ({}))) ?? {}
  if (withSummary) shell.summary = (await call('resource_summary').catch(() => null)) ?? null
}
export const prefs = $state({ theme: 'dark', accent: 'graphite', developer: false, dev_server: false })

// The top bar has room for a few small buttons and one main action. The screen that owns them sets them.
export const bar = $state({ owner: '', utility: [], primary: null })
export function setBar(owner, v = {}) {
  bar.owner = owner
  bar.utility = v.utility ?? []
  bar.primary = v.primary ?? null
}

// One colour for each pack: broken, update waiting, healthy, or never launched.
export function packStatus(p) {
  if (installs[p.id]?.state === 'error') return 'bad'
  if (notes.items.some((n) => n.kind === 'mods' && n.pack === p.id)) return 'warn'
  if (p.ready && p.last_played) return 'ok'
  return 'idle'
}
