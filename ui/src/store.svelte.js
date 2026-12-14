import { call, listen } from './lib.js'
import { pick, faceFor } from './sayings.js'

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
    speak('launch', 9000)
  })
  listen('game-log', ({ id, line }) => {
    const l = (games.lines[id] ??= [])
    l.push(line)
    if (l.length > 500) l.splice(0, l.length - 500)
  })
  listen('game-exit', async ({ id, code }) => {
    games.running[id] = false
    // Pressing Stop ends the game on purpose, which looks like a crash from the outside. That is not one.
    const onPurpose = stopping.delete(id)
    if (!code || onPurpose) { speak('back', 9000); return }
    speak('crash', 9000, 'sad')
    const info = (await call('crash_info', { id }).catch(() => null)) ?? null
    crash.id = id
    crash.code = code
    crash.info = info
  })
}

// Games Berger was asked to stop. When one of them exits, it is not shown as a crash.
const stopping = new Set()
export function stopGame(id) {
  stopping.add(id)
  return call('kill_game', { id }).then((ok) => { if (!ok) stopping.delete(id); return ok })
}
// The game that just crashed, and what Berger found out about it. `id` is null when there is nothing to show.
export const crash = $state({ id: null, code: 0, info: null })

// The mascot talks. `talk.text` is what the speech bubble shows and `talk.face` is the face to make while it does.
// Both clear on their own after a few seconds.
export const talk = $state({ text: '', face: '' })
let talkTimer
export function speak(kind, ms = 8000, face) {
  const name = accounts.list.find((a) => a.active)?.name ?? accounts.list[0]?.name ?? 'friend'
  talk.text = pick(kind, name)
  talk.face = face ?? faceFor(kind)
  clearTimeout(talkTimer)
  talkTimer = setTimeout(() => { talk.text = ''; talk.face = '' }, ms)
}
// A hello when the app opens, then a joke a little later. Only once per run.
let greeted = false
export function greet() {
  if (greeted) return
  greeted = true
  speak('hello', 7000)
  setTimeout(() => { if (Date.now() - lastPoke > 4000) speak('joke', 10000) }, 9000)
}
// Clicking the mascot tickles it. A few clicks in a row make it dizzy, a lot make it angry, and it stays cross for a while.
let pokes = []
let madUntil = 0
let wasMad = false
let lastPoke = 0
export function poke() {
  const now = Date.now()
  lastPoke = now
  if (now < madUntil) return speak('mad', 3500, 'angry')
  if (wasMad) { wasMad = false; return speak('calm', 4000, 'happy') }
  pokes = pokes.filter((t) => now - t < 4000)
  pokes.push(now)
  if (pokes.length >= 8) { madUntil = now + 9000; wasMad = true; pokes = []; return speak('angry', 4500, 'angry') }
  if (pokes.length >= 5) return speak('dizzy', 3000, 'dizzy')
  speak('tickle', 3000)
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
// packTab asks the pack page to open on one of its tabs (for example 'logs'). The page takes it and clears it.
export const ui = $state({ coverDrop: false, frameDrop: false, appUpdate: false, packTab: null })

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
export const shell = $state({ counts: {}, summary: null, browseType: '' })
export async function loadShell(withSummary = true) {
  shell.counts = (await call('pack_counts').catch(() => ({}))) ?? {}
  if (withSummary) shell.summary = (await call('resource_summary').catch(() => null)) ?? null
}
export const prefs = $state({ theme: 'dark', accent: 'cream', developer: false, dev_server: false, bg: 'stars', starDensity: 3, constDensity: 3, hats: true, sounds: true })

// Saves a change to the launcher settings from outside the Settings page (like the mascot's right-click menu).
export async function savePref(patch) {
  if ('mascot_hats' in patch) prefs.hats = patch.mascot_hats
  if ('ui_sounds' in patch) prefs.sounds = patch.ui_sounds
  try {
    const cur = await call('get_settings')
    await call('save_settings', { settings: { ...cur, ...patch } })
  } catch (e) { say(String(e), true) }
}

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
