<script>
  import Burger from './Burger.svelte'
  import Home from './Home.svelte'
  import Pack from './Pack.svelte'
  import Browse from './Browse.svelte'
  import Upgrade from './Upgrade.svelte'
  import Settings from './Settings.svelte'
  import Accounts from './Accounts.svelte'
  import Screenshots from './Screenshots.svelte'
  import Palette from './Palette.svelte'
  import Notifications from './Notifications.svelte'
  import { call, applyAccent } from './lib.js'
  import { toast, notes, checkUpdates, watchInstalls, watchGames, loadAccounts, activeAccount } from './store.svelte.js'

  let screen = $state('home')
  let pack = $state(null)

  const nav = [
    ['home', 'Home', 'M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z'],
    ['browse', 'Browse', 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z'],
    ['upgrade', 'Upgrade Center', 'M12 19V5M5 12l7-7 7 7'],
    ['screens', 'Screenshots', 'M4 5h16v14H4zM4 15l5-5 4 4 3-3 4 4'],
    ['settings', 'Settings', 'M4 7h9M17 7h3M4 12h3M11 12h9M4 17h11M19 17h1M13 7a2 2 0 1 0 4 0a2 2 0 1 0-4 0M7 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M15 17a2 2 0 1 0 4 0a2 2 0 1 0-4 0']
  ]

  const openPack = (p) => { pack = p; screen = 'pack' }
  const openUpgrade = (p) => { pack = p; screen = 'upgrade' }
  const openBrowse = (p) => { pack = p; screen = 'browse' }

  let packs = $state([])
  let palette = $state(false)
  const pinned = $derived(packs.filter((p) => p.favorite))
  const refresh = () => call('list_instances').then((l) => { packs = l ?? []; if (pack) pack = packs.find((p) => p.id === pack.id) ?? pack }).catch(() => {})
  // Look for updates a little after start, then every few hours while the app stays open.
  $effect(() => {
    const first = setTimeout(checkUpdates, 15000)
    const again = setInterval(checkUpdates, 6 * 3600 * 1000)
    return () => { clearTimeout(first); clearInterval(again) }
  })
  const openById = (id) => { const p = packs.find((x) => x.id === id); if (p) { pack = p; screen = 'pack' } }
  // The sidebar list follows the Home list: reload whenever the screen changes.
  $effect(() => { screen; refresh() })
  const go = ({ screen: s, pack: p }) => { if (p) pack = p; screen = s }
  function keys(e) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); refresh(); palette = !palette }
  }

  watchInstalls()
  watchGames()
  loadAccounts()
  call('get_settings').then((s) => applyAccent(s.accent)).catch(() => {})
</script>

<svelte:window onkeydown={keys} />

<div class="shell">
  <nav>
    <div class="brand"><Burger size={22} /><span>BERGER</span>
      <button class="bell" aria-label="Updates{notes.items.length ? ', ' + notes.items.length + ' waiting' : ''}" aria-expanded={notes.open} onclick={() => (notes.open = !notes.open)}>
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9a6 6 0 0 1 12 0c0 6 2 7 2 7H4s2-1 2-7M10 20a2 2 0 0 0 4 0" /></svg>
        {#if notes.items.length}<span class="badge">{notes.items.length}</span>{/if}
      </button>
    </div>
    {#if notes.open}<Notifications onpack={openById} onsettings={() => (screen = 'settings')} />{/if}
    <div class="links">
      {#each nav as [k, t, d]}
        <button class:on={screen === k || (k === 'home' && screen === 'pack')} disabled={k === 'upgrade' && !pack} onclick={() => (screen = k)}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path {d} /></svg>{t}
        </button>
      {/each}
    </div>
    {#if pinned.length}
      <div class="pins">
        <div class="label" style="padding:0 10px 4px">PINNED</div>
        {#each pinned as p (p.id)}<button class:on={screen === 'pack' && pack?.id === p.id} onclick={() => openPack(p)}><span class="dot">{p.name[0]}</span>{p.name}</button>{/each}
      </div>
    {/if}
    <button class="user" onclick={() => (screen = 'accounts')} aria-label="Accounts">
      <div class="avatar">{activeAccount()?.name?.[0] ?? ''}</div>
      <div style="text-align:left"><div>{activeAccount()?.name ?? 'Not signed in'}</div><div class="muted" style="font-size:12px">{activeAccount() ? 'Skins and accounts' : 'Sign in with Microsoft'}</div></div>
    </button>
  </nav>
  <main>
    {#if screen === 'home'}<Home onopen={openPack} onupgrade={openUpgrade} onaccount={() => (screen = 'accounts')} />
    {:else if screen === 'accounts'}<Accounts />
    {:else if screen === 'screens'}<Screenshots />
    {:else if screen === 'browse'}{#key pack?.id}<Browse {pack} onhome={() => (screen = 'home')} />{/key}
    {:else if screen === 'settings'}<Settings />
    {:else if pack}
      {#if screen === 'pack'}{#key pack.id}<Pack {pack} onbrowse={openBrowse} onaccount={() => (screen = 'accounts')} onopen={openPack} onrefresh={refresh} />{/key}
      {:else}{#key pack.id}<Upgrade {pack} />{/key}{/if}
    {/if}
  </main>
  {#if palette}<Palette {packs} screens={nav.filter((n) => n[0] !== 'upgrade').concat([['accounts', 'Accounts']])} onpick={go} onclose={() => (palette = false)} />{/if}
  {#if toast.text}<div class="toast" class:bad={toast.bad} role="status">{toast.text}</div>{/if}
</div>

<style>
  .shell{display:flex;height:100%}
  nav{width:232px;flex-shrink:0;border-right:1px solid var(--line);background:var(--side);padding:18px 12px;display:flex;flex-direction:column;gap:18px}
  .brand{display:flex;align-items:center;gap:10px;padding:0 6px;font-weight:700;font-size:15px;letter-spacing:.06em}
  .links{display:flex;flex-direction:column;gap:2px}
  .links button{display:flex;align-items:center;gap:10px;width:100%;text-align:left;padding:8px 10px;border:0;border-radius:6px;background:transparent;color:var(--mute)}
  .links button.on{background:#18181a;color:var(--text)}
  .links button:disabled{opacity:.4;cursor:default}
  .bell{margin-left:auto;position:relative;background:none;border:0;color:var(--mute);padding:4px;border-radius:6px;display:flex}
  .bell:hover{color:var(--text)}
  .badge{position:absolute;top:-3px;right:-4px;min-width:15px;height:15px;border-radius:8px;background:var(--accent);color:var(--bg);font-size:10px;font-weight:700;display:flex;align-items:center;justify-content:center;padding:0 3px}
  nav{position:relative}
  .pins{display:flex;flex-direction:column;gap:2px}
  .pins button{display:flex;align-items:center;gap:10px;width:100%;text-align:left;padding:6px 10px;border:0;border-radius:6px;background:transparent;color:var(--mute)}
  .pins button.on{background:#18181a;color:var(--text)}
  .dot{width:18px;height:18px;border-radius:4px;border:1px solid var(--line2);display:flex;align-items:center;justify-content:center;font-size:11px;text-transform:uppercase}
  .user{margin-top:auto;display:flex;align-items:center;gap:10px;padding:12px 6px 0;border:0;border-top:1px solid var(--line);background:none;font-size:13px;width:100%;color:var(--text)}
  .avatar{width:28px;height:28px;border-radius:50%;background:var(--line);display:flex;align-items:center;justify-content:center;font-weight:600;text-transform:uppercase}
  main{flex:1;min-width:0;height:100%}
</style>
