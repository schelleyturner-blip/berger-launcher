<script>
  import { call, listen, fmtBytes } from './lib.js'
  import Mascot from './Mascot.svelte'
  // The window for updating Berger itself: it checks, shows what is new, downloads with a progress bar, then installs.
  // Nothing can be closed by accident while the download or install is running.
  let { onclose } = $props()
  const PAGE = 'https://github.com/schelleyturner-blip/berger-launcher/releases/latest'

  let phase = $state('checking') // checking | none | notset | available | downloading | installing | error
  let info = $state(null)
  let current = $state('')
  let done = $state(0)
  let total = $state(0)
  let err = $state('')
  let failedAt = $state('check') // which step an error came from
  let box = $state()
  const opener = typeof document !== 'undefined' ? document.activeElement : null
  const busy = $derived(phase === 'downloading' || phase === 'installing')
  const pct = $derived(total ? Math.min(100, Math.round((done / total) * 100)) : 0)

  async function look() {
    phase = 'checking'
    err = ''
    try {
      const r = await call('app_update_check')
      current = r.current
      if (!r.setup) phase = 'notset'
      else if (r.update) { info = r.update; phase = 'available' }
      else phase = 'none'
    } catch (e) { err = String(e); failedAt = 'check'; phase = 'error' }
  }
  look()

  async function install() {
    phase = 'downloading'
    done = 0
    total = 0
    err = ''
    const off = await listen('app-update', (p) => {
      if (p.stage === 'download') { done = p.done; total = p.total }
      else if (p.stage === 'install') phase = 'installing'
    })
    try {
      await call('app_update_install')
      // On Windows the installer takes over and Berger closes by itself. Elsewhere Berger opens again from here.
      phase = 'installing'
      await new Promise((r) => setTimeout(r, 1500)) // let him finish the burger
      await call('restart_app')
    } catch (e) { err = String(e); failedAt = 'install'; phase = 'error' }
    off?.()
  }

  // Each step has different buttons, so focus moves to the first one (or the window itself while it is busy).
  $effect(() => { phase; (box?.querySelector('[data-first]') ?? box)?.focus() })
  $effect(() => () => opener?.focus?.())
  function key(e) {
    if (e.key === 'Escape') { e.stopPropagation(); if (!busy) onclose() }
    if (e.key !== 'Tab') return
    const f = [...box.querySelectorAll('button:not(:disabled)')]
    if (!f.length) { e.preventDefault(); return }
    const [a, z] = [f[0], f[f.length - 1]]
    if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus() }
    else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus() }
  }
</script>

<div class="scrim back" role="presentation" onclick={() => !busy && onclose()}>
  <div class="up modal" role="dialog" aria-modal="true" aria-labelledby="up-t" tabindex="-1" bind:this={box} onclick={(e) => e.stopPropagation()} onkeydown={key}>
    <h2 id="up-t">
      {#if phase === 'available'}Berger {info.version} is ready
      {:else if phase === 'downloading'}Downloading Berger {info?.version}
      {:else if phase === 'installing'}Installing Berger {info?.version}
      {:else if phase === 'none'}You are up to date
      {:else if phase === 'notset'}Updates are not set up in this build
      {:else if phase === 'error'}{failedAt === 'check' ? 'Could not check for updates' : 'The update did not finish'}
      {:else}Checking for updates{/if}
    </h2>

    <div class="body" aria-live="polite">
      {#if phase === 'checking'}
        <div class="eat"><Mascot face="thinking" size={104} /></div>
        <div class="muted" role="status">Looking for a newer version…</div>
      {:else if phase === 'none'}
        <div class="eat"><Mascot face="cool" size={104} /></div>
        <div>You have Berger {current}, which is the newest version.</div>
      {:else if phase === 'notset'}
        <div>This copy of Berger was built without the key that checks updates. Download the newest installer from GitHub instead.</div>
      {:else if phase === 'available'}
        <div class="eat"><Mascot face="excited" size={104} /></div>
        <div class="tnum">You have {current}. Your packs, worlds and settings are not touched by an update.</div>
        {#if info.notes}<div class="notes mono" tabindex="0" aria-label="What is new">{info.notes}</div>{/if}
      {:else if phase === 'downloading'}
        <div class="eat"><Mascot face="happy" size={120} label="The Berger mascot while the update downloads" /></div>
        <div class="bar" role="progressbar" aria-label="Download progress" aria-valuemin="0" aria-valuemax="100" aria-valuenow={total ? pct : undefined}><i style="width:{pct}%"></i></div>
        <div class="muted tnum">{total ? `${fmtBytes(done)} of ${fmtBytes(total)} (${pct}%)` : fmtBytes(done)}</div>
      {:else if phase === 'installing'}
        <div class="eat"><Mascot face="party" size={120} label="The Berger mascot while the update installs" /></div>
        <div class="muted" role="status">Berger will close and open again by itself. This takes a few seconds.</div>
      {:else}
        <div class="eat"><Mascot face="sad" size={96} /></div>
        <div class="err" role="alert">{err}</div>
        <div class="muted">Nothing was changed. You can try again, or download the installer from GitHub.</div>
      {/if}
    </div>

    {#if !busy && phase !== 'checking'}<div class="foot">
      {#if phase === 'available'}
        <button class="btn" data-first onclick={onclose}>Later</button>
        <button class="btn primary" onclick={install}>Update and restart</button>
      {:else if phase === 'notset' || phase === 'error'}
        <button class="btn" data-first onclick={onclose}>Close</button>
        {#if phase === 'error'}<button class="btn" onclick={look}>Try again</button>{/if}
        <button class="btn primary" onclick={() => call('open_url', { url: PAGE })}>Open the download page</button>
      {:else if phase === 'none'}
        <button class="btn primary" data-first onclick={onclose}>Done</button>
      {/if}
    </div>{/if}
  </div>
</div>

<style>
  .back{display:grid;place-items:center}
  .up{width:min(500px,calc(100vw - 48px));padding:20px 24px;display:flex;flex-direction:column;gap:12px}
  h2{margin:0;font-size:16px;font-weight:500;line-height:24px}
  .body{display:flex;flex-direction:column;gap:10px;font-size:13px;color:var(--text-2);min-height:44px}
  .notes{max-height:180px;overflow:auto;white-space:pre-wrap;font-size:12px;line-height:1.5;padding:10px 12px;background:var(--bg-sidebar);border:1px solid var(--line-faint);border-radius:6px;color:var(--text)}
  .err{color:var(--bad)}
  .foot{display:flex;justify-content:flex-end;gap:8px;margin-top:4px;min-height:32px}
  .eat{display:flex;justify-content:center;padding:4px 0 2px}
</style>
