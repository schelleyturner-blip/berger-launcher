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
  import PackIcon from './PackIcon.svelte'
  import Developer from './Developer.svelte'
  import WindowControls from './WindowControls.svelte'
  import Splash from './Splash.svelte'
  import { barIcons } from './barIcons.js'
  import Notifications from './Notifications.svelte'
  import Skins from './Skins.svelte'
  import AppUpdate from './AppUpdate.svelte'
  import StorageGate from './StorageGate.svelte'
  import CrashWindow from './CrashWindow.svelte'
  import Timeline from './Timeline.svelte'
  import { watchClicks } from './sounds.js'
  import { setWall } from './wall.js'
  import Sky from './Sky.svelte'
  import { call, applyAccent, applyTheme, applyColors, applyMotion, resolveTheme, fmtBytes, loaderLabel } from './lib.js'
  import { toast, notes, bar, shell, prefs, packStatus, loadShell, checkUpdates, ui, watchInstalls, watchGames, loadAccounts, activeAccount, crash } from './store.svelte.js'

  let screen = $state('home')
  // The very first run, or a missing drive, is dealt with before anything else is shown.
  let gate = $state(null)
  call('storage_status').then((s) => { if (s && (s.needed || s.missing)) gate = s }).catch(() => {})
  let pack = $state(null)
  let packs = $state([])
  let palette = $state(false)
  let moreOpen = $state(false)
  let switcher = $state(false)
  let collapsed = $state(false)
  try { collapsed = localStorage.getItem('berger-rail') === 'collapsed' } catch {}

  const nav = [
    ['home', 'Home', 'M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z'],
    ['browse', 'Browse', 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z'],
    ['upgrade', 'Upgrade Center', 'M12 19V5M5 12l7-7 7 7'],
    ['skins', 'Skins', 'M12 4a3 3 0 1 0 0 6a3 3 0 0 0 0-6zM5 20c0-4 3-6 7-6s7 2 7 6'],
    ['timeline', 'Timeline', 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM12 7v5l3 2'],
    ['screens', 'Screenshots', 'M4 5h16v14H4zM4 15l5-5 4 4 3-3 4 4'],
    ['settings', 'Settings', 'M4 7h9M17 7h3M4 12h3M11 12h9M4 17h11M19 17h1M13 7a2 2 0 1 0 4 0a2 2 0 1 0-4 0M7 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M15 17a2 2 0 1 0 4 0a2 2 0 1 0-4 0']
  ]
  const devNav = ['developer', 'Developer', 'M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16']
  const crumbName = { developer: 'Developer', home: 'Home', accounts: 'Accounts', skins: 'Skins', screens: 'Screenshots', timeline: 'Timeline', settings: 'Settings' }

  const openPack = (p) => { pack = p; screen = 'pack' }
  const openUpgrade = (p) => { pack = p; screen = 'upgrade' }
  // The new pack from an upgrade is not in the list yet, so reload the list before opening it.
  const openNew = async (id) => { packs = (await call('list_instances').catch(() => packs)) ?? packs; openById(id) }
  const crashPack = $derived(packs.find((p) => p.id === crash.id))
  const closeCrash = () => { crash.id = null; crash.info = null }
  const showCrash = (tab) => { const p = crashPack; closeCrash(); if (p) { openPack(p); ui.packTab = tab } }
  const afterDelete = async () => { await refresh(); pack = null; screen = 'home' }
  const openBrowse = (p) => { pack = p; screen = 'browse' }
  const openById = (id) => { const p = packs.find((x) => x.id === id); if (p) openPack(p) }
  // Upgrade Center and Browse work on one pack. With none chosen yet, take the first.
  function goto(k) {
    if ((k === 'upgrade' || k === 'browse') && !pack && packs.length) pack = packs[0]
    screen = k
  }
  const pinned = $derived(packs.filter((p) => p.favorite))
  const others = $derived(packs.filter((p) => !p.favorite))
  const onPackScreen = $derived(['pack', 'browse', 'upgrade'].includes(screen) && pack)
  const owned = $derived(bar.owner === screen)
  const sum = $derived(shell.summary)

  const refresh = () => call('list_instances').then((l) => { packs = l ?? []; if (pack) pack = packs.find((p) => p.id === pack.id) ?? pack; loadShell(false) }).catch(() => {})
  // The sidebar list follows the screen: reload whenever it changes. The disk summary is slower, so it reloads less often.
  let lastSummary = 0
  $effect(() => {
    screen
    refresh()
    if (Date.now() - lastSummary > 30000) { lastSummary = Date.now(); loadShell(true) }
  })
  // Look for updates a little after start, then every few hours while the app stays open.
  $effect(() => {
    const first = setTimeout(checkUpdates, 15000)
    const again = setInterval(checkUpdates, 6 * 3600 * 1000)
    return () => { clearTimeout(first); clearInterval(again) }
  })

  const go = ({ screen: s, pack: p }) => { if (p) pack = p; screen = s }
  function keys(e) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); refresh(); palette = !palette }
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'b') { e.preventDefault(); toggleRail() }
    else if (e.key === 'Escape' && switcher) switcher = false
  }
  function toggleRail() {
    collapsed = !collapsed
    try { localStorage.setItem('berger-rail', collapsed ? 'collapsed' : 'open') } catch {}
  }

  // Theme: the toggle flips Paper and Charcoal and saves the choice. System follows the computer.
  async function flipTheme() {
    const next = resolveTheme(prefs.theme) === 'dark' ? 'light' : 'dark'
    prefs.theme = next
    applyTheme(next)
    try { await call('save_settings', { settings: { ...(await call('get_settings')), theme: next } }) } catch {}
  }
  $effect(() => {
    if (prefs.theme !== 'system' || typeof matchMedia === 'undefined') return
    const mq = matchMedia('(prefers-color-scheme: dark)')
    const on = () => applyTheme('system')
    mq.addEventListener('change', on)
    return () => mq.removeEventListener('change', on)
  })

  // The welcome screen shows once per start, unless animations are off.
  let splash = $state(typeof document !== 'undefined' && document.documentElement.getAttribute('data-motion') !== 'off')
  watchInstalls()
  watchGames()
  watchClicks(() => prefs.sounds)
  loadAccounts()
  call('get_settings').then((s) => {
    prefs.theme = s.theme ?? 'dark'
    prefs.accent = s.accent
    prefs.developer = !!s.developer
    prefs.dev_server = !!s.dev_server
    prefs.bg = s.bg_kind ?? 'stars'
    prefs.starDensity = s.bg_star_density ?? 3
    prefs.constDensity = s.bg_const_density ?? 3
    prefs.hats = s.mascot_hats ?? true
    prefs.sounds = s.ui_sounds ?? true
    applyTheme(prefs.theme)
    applyAccent(s.accent)
    applyColors(s.colors_light, s.colors_dark)
    applyMotion(s.animations)
    call('wallpaper_data').catch(() => null).then((pic) => setWall(s, pic ?? null))
  }).catch(() => {})

  // A small dot on Settings while a newer Berger is waiting. The Updates bell shows it too.
  const appUpdateWaiting = $derived(notes.items.some((i) => i.kind === 'app'))

  const pct = (v, t) => (t > 0 ? Math.min(100, Math.round((v / t) * 100)) : 0)
</script>

<svelte:window onkeydown={keys} />

<div class="shell">
  <aside class="rail" class:collapsed>
    <div class="strip">
      <div class="mark" title="Berger Launcher" data-tauri-drag-region><Burger size={22} /></div>
      <div class="betatag" title="Berger is in beta. Expect rough edges and frequent updates.">BETA</div>
      <div class="icons">
        {#each (prefs.developer ? [...nav.slice(0, -1), devNav, nav[nav.length - 1]] : nav) as [k, t, d]}
          <button class="ico" class:on={screen === k || (k === 'home' && screen === 'pack')} disabled={(k === 'upgrade' || k === 'browse') && !packs.length && !pack} aria-label={t + (k === 'settings' && appUpdateWaiting ? ', update available' : '')} title={k === 'settings' && appUpdateWaiting ? 'Settings (update available)' : t} onclick={() => goto(k)}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path {d} /></svg>
            {#if k === 'settings' && appUpdateWaiting}<span class="dot" aria-hidden="true"></span>{/if}
          </button>
        {/each}
      </div>
      <div class="bottom">
        <button class="ico" aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'} title="{collapsed ? 'Expand' : 'Collapse'} sidebar (Ctrl+B)" onclick={toggleRail}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={collapsed ? 'M9 5l7 7-7 7' : 'M15 5l-7 7 7 7'} /></svg>
        </button>
        <button class="ico" aria-label="Updates{notes.items.length ? ', ' + notes.items.length + ' waiting' : ''}" aria-expanded={notes.open} title="Updates" onclick={() => (notes.open = !notes.open)}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9a6 6 0 0 1 12 0c0 6 2 7 2 7H4s2-1 2-7M10 20a2 2 0 0 0 4 0" /></svg>
          {#if notes.items.length}<span class="badge tnum">{notes.items.length}</span>{/if}
        </button>
        <button class="ico" aria-label="Switch to {resolveTheme(prefs.theme) === 'dark' ? 'Paper' : 'Charcoal'} theme" title="{resolveTheme(prefs.theme) === 'dark' ? 'Paper' : 'Charcoal'} theme" onclick={flipTheme}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            {#if resolveTheme(prefs.theme) === 'dark'}<path d="M12 8a4 4 0 1 0 0 8a4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />{:else}<path d="M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z" />{/if}
          </svg>
        </button>
        <button class="avatar" class:on={screen === 'accounts'} aria-label="Accounts" title={activeAccount()?.name ?? 'Sign in with Microsoft'} onclick={() => (screen = 'accounts')}>{activeAccount()?.name?.[0] ?? '?'}</button>
      </div>
    </div>

    {#if !collapsed}
      <div class="ctx">
        <div class="ctxbody">
          {#if packs.length === 0}<div class="meta" style="padding:8px 12px">No packs yet.</div>{/if}
          {#if pinned.length}
            <div class="kicker grp">Pinned</div>
            {#each pinned as p (p.id)}
              <button class="prow" class:on={screen === 'pack' && pack?.id === p.id} onclick={() => openPack(p)}>
                <PackIcon pack={p} size={18} status={packStatus(p) === 'idle' ? '' : packStatus(p)} /><span class="nm">{p.name}</span><span class="n tnum">{shell.counts[p.id] ?? ''}</span>
              </button>
            {/each}
          {/if}
          {#if others.length}
            <div class="kicker grp">{pinned.length ? 'Other packs' : 'Packs'}</div>
            {#each others as p (p.id)}
              <button class="prow" class:on={screen === 'pack' && pack?.id === p.id} onclick={() => openPack(p)}>
                <PackIcon pack={p} size={18} status={packStatus(p) === 'idle' ? '' : packStatus(p)} /><span class="nm">{p.name}</span><span class="n tnum">{shell.counts[p.id] ?? ''}</span>
              </button>
            {/each}
          {/if}
        </div>
        <div class="summary" aria-label="Storage summary">
          <div class="srow"><span class="kicker">Disk footprint</span><span class="tnum">{sum ? fmtBytes(sum.disk_bytes) : '...'}</span></div>
          <div class="seg" role="img" aria-label="Packs and backups share of the footprint">
            <i style="width:{sum ? 100 - pct(sum.backup_bytes, sum.disk_bytes) : 0}%"></i><i class="bk" style="width:{sum ? pct(sum.backup_bytes, sum.disk_bytes) : 0}%"></i>
          </div>
          <div class="srow"><span class="kicker">Java</span><span class="tnum">{sum?.java ?? '...'}</span></div>
          <div class="srow"><span class="kicker">Backups</span><span class="tnum">{sum ? fmtBytes(sum.backup_bytes) : '...'}</span></div>
        </div>
      </div>
    {/if}
    {#if notes.open}<Notifications onpack={openById} onsettings={() => (screen = 'settings')} onaccount={() => (screen = 'accounts')} />{/if}
  </aside>

  <div class="col">
    <header class="top" data-tauri-drag-region>
      <nav class="crumbs" aria-label="Breadcrumb" data-tauri-drag-region>
        {#if onPackScreen}
          <button class="crumb" onclick={() => (screen = 'home')}>Instances</button><span class="sep" aria-hidden="true">/</span>
          <div class="sw">
            <button class="crumb cur" aria-haspopup="menu" aria-expanded={switcher} onclick={() => (switcher = !switcher)}>
              {pack.name}
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
            </button>
            {#if switcher}
              <div class="menu modal" role="menu">
                {#each packs as p (p.id)}
                  <button role="menuitem" class="mi" class:on={p.id === pack.id} onclick={() => { pack = p; switcher = false }}>
                    <span>{p.name}</span><span class="meta tnum">{loaderLabel[p.loader] ?? p.loader} {p.mc_version}</span>
                  </button>
                {/each}
              </div>
            {/if}
          </div>
          {#if screen !== 'pack'}<span class="sep" aria-hidden="true">/</span><span class="crumb cur">{screen === 'browse' ? 'Browse' : 'Upgrade Center'}</span>{/if}
        {:else if screen !== 'home'}
          <span class="crumb cur">{crumbName[screen] ?? 'Home'}</span>
        {/if}
      </nav>
      <div class="drag" data-tauri-drag-region></div>
      <div class="acts">
        {#if owned}
          {#each bar.utility.filter((u) => !u.more) as u}
            <button class="ibtn" disabled={u.disabled} aria-label={u.label} onclick={u.run}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{@html barIcons[u.icon] ?? ''}</svg>
              <span class="tip" role="tooltip">{u.label}</span>
            </button>
          {/each}
          {#if bar.utility.some((u) => u.more)}
            <div class="morewrap">
              <button class="ibtn" class:open={moreOpen} aria-label="More" aria-haspopup="menu" aria-expanded={moreOpen} onclick={() => (moreOpen = !moreOpen)}>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">{@html barIcons.more}</svg>
                {#if !moreOpen}<span class="tip" role="tooltip">More</span>{/if}
              </button>
              {#if moreOpen}
                <div class="scrim clear" role="presentation" onclick={() => (moreOpen = false)}></div>
                <div class="menu modal moremenu" role="menu">
                  {#each bar.utility.filter((u) => u.more) as u}
                    <button class="mi" role="menuitem" disabled={u.disabled} onclick={() => { moreOpen = false; u.run() }}>
                      <span style="display:flex;align-items:center;gap:10px"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{@html barIcons[u.icon] ?? ''}</svg>{u.label}</span>
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
          {#if bar.primary}<button class="btn primary go lg" disabled={bar.primary.disabled} onclick={bar.primary.run}>{bar.primary.label}</button>{/if}
        {/if}
      </div>
      <WindowControls />
    </header>
    <main>
      {#if prefs.bg === 'stars'}<Sky />{/if}
      {#if screen === 'home'}<Home onopen={openPack} onupgrade={openUpgrade} onaccount={() => (screen = 'accounts')} onbrowse={() => (screen = 'browse')} />
      {:else if screen === 'accounts'}<Accounts />
      {:else if screen === 'developer'}<Developer {packs} />
      {:else if screen === 'skins'}<Skins onaccount={() => (screen = 'accounts')} />
      {:else if screen === 'screens'}<Screenshots />
      {:else if screen === 'timeline'}<Timeline {packs} />
      {:else if screen === 'browse'}{#key pack?.id}<Browse {pack} {packs} onhome={() => (screen = 'home')} onpick={(id) => (pack = packs.find((p) => p.id === id) ?? pack)} />{/key}
      {:else if screen === 'settings'}<Settings />
      {:else if pack}
        {#if screen === 'pack'}{#key pack.id}<Pack {pack} onbrowse={openBrowse} onupgrade={openUpgrade} onaccount={() => (screen = 'accounts')} onopen={openPack} onrefresh={refresh} ondeleted={afterDelete} ontimeline={() => (screen = 'timeline')} />{/key}
        {:else}{#key pack.id}<Upgrade {pack} onback={() => openPack(pack)} onopen={openNew} />{/key}{/if}
      {/if}
    </main>
  </div>
  {#if palette}<Palette {packs} screens={nav.filter((n) => n[0] !== 'upgrade').concat([['accounts', 'Accounts']])} onpick={go} onclose={() => (palette = false)} />{/if}
  {#if crash.id && crashPack}<CrashWindow pack={crashPack} code={crash.code} info={crash.info} onclose={closeCrash} onlogs={() => showCrash('logs')} onhealth={() => showCrash('health')} />{/if}
  {#if gate}<StorageGate status={gate} onclose={() => (gate = null)} />{/if}
  {#if ui.appUpdate}<AppUpdate onclose={() => (ui.appUpdate = false)} />{/if}
  {#if toast.text}<div class="toast" role="status">{toast.text}</div>{/if}
</div>
{#if splash}<Splash ondone={() => (splash = false)} />{/if}
{#if switcher}<div class="scrim clear" role="presentation" onclick={() => (switcher = false)}></div>{/if}

<style>
  .shell{display:flex;height:100%;background:var(--bg-base);transition:opacity 320ms var(--ease)}
  .rail{position:relative;display:flex;width:240px;flex-shrink:0;transition:width var(--t-drawer) var(--ease);background:var(--bg-sidebar);border-right:1px solid var(--line)}
  .rail.collapsed{width:52px}
  .strip{width:48px;flex-shrink:0;display:flex;flex-direction:column;align-items:center;padding:8px 0;gap:4px;border-right:1px solid var(--line-faint)}
  .rail.collapsed .strip{width:51px;border-right:0}
  .mark :global(*){pointer-events:none}
  .mark{height:32px;display:flex;align-items:center;justify-content:center;margin-bottom:8px}
  .icons,.bottom{display:flex;flex-direction:column;align-items:center;gap:4px}
  .bottom{margin-top:auto}
  .ico{position:relative;width:32px;height:32px;display:flex;align-items:center;justify-content:center;background:none;border:0;border-radius:var(--r-ctl);color:var(--text-2);transition:background-color var(--t-hover) var(--ease),color var(--t-hover) var(--ease)}
  .ico:hover:not(:disabled){background:var(--bg-hover);color:var(--text-1)}
  .ico.on{background:var(--bg-selected);color:var(--text-1)}
  .ico.on::before{content:'';position:absolute;left:-8px;top:6px;bottom:6px;width:2px;background:var(--accent);border-radius:1px}
  .ico:disabled{opacity:.4;cursor:default}
  .betatag{align-self:center;margin:-4px 0 8px;padding:1px 4px;border:1px solid var(--line);border-radius:4px;color:var(--text-2);font-size:8px;line-height:11px;letter-spacing:.08em;user-select:none}
  .dot{position:absolute;top:5px;right:5px;width:7px;height:7px;border-radius:50%;background:var(--btn-primary-bg);box-shadow:0 0 0 2px var(--bg-sidebar)}
  .badge{position:absolute;top:1px;right:0;min-width:15px;height:15px;border-radius:8px;background:var(--btn-primary-bg);color:var(--btn-primary-fg);font-size:10px;line-height:15px;text-align:center;padding:0 3px}
  .avatar{width:28px;height:28px;margin-top:4px;border-radius:50%;border:1px solid var(--line-strong);background:var(--bg-raised);font-size:12px;text-transform:uppercase;display:flex;align-items:center;justify-content:center}
  .avatar.on{border-color:var(--text-1)}
  .ctx{width:192px;display:flex;flex-direction:column;min-width:0}
  .ctxbody{flex:1;overflow-y:auto;padding:8px 8px 0}
  .grp{padding:12px 8px 4px}
  .prow{display:flex;align-items:center;gap:8px;width:100%;height:28px;padding:0 8px;border:0;border-radius:var(--r-ctl);background:none;text-align:left;color:var(--text-2);position:relative;transition:background-color var(--t-hover) var(--ease)}
  .prow:hover{background:var(--bg-hover);color:var(--text-1)}
  .prow.on{background:var(--bg-selected);color:var(--text-1)}
  .prow.on::before{content:'';position:absolute;left:-8px;top:5px;bottom:5px;width:2px;background:var(--accent);border-radius:1px}
  .nm{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .n{font-size:12px;color:var(--text-2)}
  .summary{margin:8px;padding:10px 12px;border:1px solid var(--line);border-radius:var(--r-panel);background:var(--bg-raised);display:flex;flex-direction:column;gap:6px;font-size:12px}
  .srow{display:flex;justify-content:space-between;align-items:baseline;gap:8px}
  .seg{display:flex;height:2px;background:var(--line);border-radius:1px;overflow:hidden}
  .seg i{display:block;height:100%;background:var(--accent)}
  .seg i.bk{background:var(--text-3)}
  .col{flex:1;min-width:0;display:flex;flex-direction:column;height:100%}
  .top{height:48px;flex-shrink:0;display:flex;align-items:center;justify-content:space-between;gap:16px;padding:0 8px 0 24px;border-bottom:1px solid var(--line);background:var(--bg-base);user-select:none}
  .crumbs{display:flex;align-items:center;gap:8px;min-width:0}
  .sep{color:var(--text-3)}
  .crumb{background:none;border:0;padding:2px 4px;border-radius:var(--r-ctl);color:var(--text-2);display:inline-flex;align-items:center;gap:4px;white-space:nowrap}
  button.crumb:hover{background:var(--bg-hover);color:var(--text-1)}
  .crumb.cur{color:var(--text-1);font-weight:500}
  .sw{position:relative;z-index:85}
  .menu{position:absolute;top:30px;left:0;min-width:240px;max-height:320px;overflow-y:auto;padding:4px;z-index:86}
  .mi{display:flex;justify-content:space-between;gap:16px;width:100%;height:28px;align-items:center;padding:0 8px;background:none;border:0;border-radius:var(--r-ctl);text-align:left}
  .mi:hover{background:var(--bg-hover)}
  .mi.on{background:var(--bg-selected)}
  .drag{flex:1;align-self:stretch;min-width:16px}
  .acts{display:flex;align-items:center;gap:6px}
  .ibtn{position:relative;display:inline-flex;align-items:center;justify-content:center;width:30px;height:30px;padding:0;background:none;border:1px solid transparent;border-radius:var(--r-ctl);color:var(--text-2);transition:background-color var(--t-hover) var(--ease),color var(--t-hover) var(--ease)}
  .ibtn:hover:not(:disabled),.ibtn.open{background:var(--bg-hover);color:var(--text-1)}
  .ibtn:disabled{opacity:.4}
  .tip{position:absolute;top:calc(100% + 6px);right:0;z-index:90;width:max-content;padding:4px 8px;background:var(--bg-overlay);border:1px solid var(--line-strong);border-radius:var(--r-ctl);font-size:12px;color:var(--text-1);opacity:0;visibility:hidden;pointer-events:none;transition:opacity var(--t-hover) var(--ease)}
  .ibtn:hover .tip,.ibtn:focus-visible .tip{opacity:1;visibility:visible}
  .morewrap{position:relative}
  .moremenu{left:auto;right:0;top:34px;min-width:210px}
  .moremenu .mi{white-space:nowrap}
  main{flex:1;min-height:0;position:relative;background:var(--wall-img,none) center/cover no-repeat}
  main > :global(.page){position:relative;z-index:1}
  :global(:root[data-wall='pixel']) main{image-rendering:pixelated}
  .scrim.clear{background:none;z-index:84}
</style>
