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
export async function play(pack, needAccount) {
  const a = activeAccount()
  if (!a) {
    say('Sign in with Microsoft first.', true)
    needAccount?.()
    return
  }
  try {
    await call('launch', { id: pack.id, account: a.id })
  } catch (e) {
    say(String(e), true)
  }
}
