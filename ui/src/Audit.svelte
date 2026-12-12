<script>
  import { call, fmtDate, fmtSize, trustMeta, trustText } from './lib.js'
  import { say } from './store.svelte.js'
  import Icon from './Icon.svelte'

  let { pack, report, icons = {}, busy, focus, onrun, onclose, onchanged } = $props()

  let chip = $state('all')
  let open = $state('')
  let working = $state('')

  const entries = $derived(report?.entries ?? [])
  const counts = $derived({
    all: entries.length,
    unknown: entries.filter((e) => e.trust === 'unknown').length,
    flagged: entries.filter((e) => e.trust === 'flagged').length,
    verified: entries.filter((e) => e.trust === 'verified').length
  })
  const shown = $derived(entries.filter((e) => chip === 'all' || e.trust === chip))

  // The page asks for a chip ("flagged") or one jar by file name.
  $effect(() => {
    if (!focus) return
    if (focus.name) { chip = 'all'; open = focus.name } else if (focus.chip) { chip = focus.chip; open = '' }
  })

  const label = (e) => (e.registry?.project ? `${e.registry.project}${e.registry.version ? ' ' + e.registry.version : ''}` : e.name.replace(/\.disabled$/, ''))

  async function quarantine(e) {
    working = e.name
    try {
      await call('quarantine_mod', { id: pack.id, name: e.name, reason: e.trust === 'flagged' ? 'flagged by scan' : 'moved by you' })
      say('Moved to quarantine. You can restore it from the list below.')
      open = ''
      await onchanged()
    } catch (err) { say(String(err), true) }
    working = ''
  }
  async function restore(q) {
    working = q.stored
    try {
      await call('restore_mod', { id: pack.id, stored: q.stored })
      say(`Restored ${q.name}.`)
      await onchanged()
    } catch (err) { say(String(err), true) }
    working = ''
  }
  const obf = { none: '', some: 'Some class names are shortened.', heavy: 'Many class names are shortened. Plenty of released mods do this, so it is not a finding on its own.' }
</script>

<div class="drawer audit" aria-label="Jar audit">
  <div class="head">
    <div>
      <div class="title">Audit Mods</div>
      <div class="muted sub">
        {#if !report}{busy ? 'Checking your mods...' : 'No results yet.'}
        {:else}{counts.all} {counts.all === 1 ? 'mod' : 'mods'} · {counts.verified} verified · {counts.unknown} unrecognised · {counts.flagged} to review{busy ? ' · checking...' : ''}{/if}
      </div>
    </div>
    <div class="acts">
      <button class="btn" disabled={busy} onclick={() => onrun(true)} title="Ask the registries again and ignore saved answers">Check again</button>
      <button class="btn" onclick={onclose}>Close</button>
    </div>
  </div>

  {#if report?.offline}<div class="muted note">Offline mode is on, so nothing leaves your computer. Answers come from the saved list and the local scan.</div>{/if}
  {#if report?.note}<div class="muted note">{report.note}</div>{/if}
  {#if report?.unreadable?.length}<div class="muted note">Could not read: {report.unreadable.join(', ')}</div>{/if}

  <div class="chips" role="group" aria-label="Filter mods">
    <button class="chip" class:on={chip === 'all'} aria-pressed={chip === 'all'} onclick={() => (chip = 'all')}>All <span class="tnum">{counts.all}</span></button>
    <button class="chip" class:on={chip === 'unknown'} aria-pressed={chip === 'unknown'} onclick={() => (chip = 'unknown')}>Unrecognised <span class="tnum">{counts.unknown}</span></button>
    <button class="chip" class:on={chip === 'flagged'} aria-pressed={chip === 'flagged'} onclick={() => (chip = 'flagged')}>Review <span class="tnum">{counts.flagged}</span></button>
  </div>

  {#if report && shown.length === 0}
    <div class="muted empty">{chip === 'flagged' ? 'Nothing needs review.' : chip === 'unknown' ? 'Every mod matched a registry or was flagged.' : 'No mods in this pack yet.'}</div>
  {/if}

  <div class="list">
    {#each shown as e (e.name)}
      <div class="row" class:off={!e.enabled}>
        <div class="line">
          <button class="ib" class:review={e.trust === 'flagged'} title="{trustMeta[e.trust].label}. {trustText(e, true)}" aria-label="{trustMeta[e.trust].label}: {e.name}. Open details" onclick={() => (open = open === e.name ? '' : e.name)}><Icon src={icons[e.name.replace(/\.disabled$/, '')]} name={label(e)} size={22} /></button>
          <button class="name" aria-expanded={open === e.name} onclick={() => (open = open === e.name ? '' : e.name)}>{label(e)}</button>
          <span class="muted st">{trustMeta[e.trust].label}</span>
          {#if e.cached}<span class="chip">Cached</span>{/if}
          {#if !e.enabled}<span class="chip">Off</span>{/if}
          <span class="muted size">{fmtSize(e.size)}</span>
        </div>
        {#if open === e.name}
          <div class="inspect">
            <p>{trustText(e)}</p>
            {#if e.loader_note}<p class="muted">{e.loader_note}. This is only a note, the mod may still work.</p>{/if}
            {#if e.scan}
              <div class="facts mono">
                {#if e.scan.loaders.length}<span>{e.scan.loaders.join(' + ')}</span>{/if}
                {#if e.scan.mod_id}<span>id {e.scan.mod_id}</span>{/if}
                <span>{e.scan.classes} classes</span>
                {#if e.scan.nested_jars}<span>{e.scan.nested_jars} bundled jars</span>{/if}
                {#if e.scan.signed}<span>signed</span>{/if}
              </div>
              {#if obf[e.scan.obfuscation]}<p class="muted">{obf[e.scan.obfuscation]}</p>{/if}
              {#if e.scan.incomplete}<p class="muted">Scan incomplete: {e.scan.incomplete}.</p>{/if}
              {#each e.scan.hits as h}
                <div class="hit">
                  <div><span class="w {h.weight}">{h.weight}</span> <b>{h.rule}</b> <span class="muted">{h.why}</span></div>
                  <div class="mono cls">{h.class}</div>
                  <div class="mono matched">{h.matched.join('   ')}</div>
                </div>
              {/each}
              {#if e.trust === 'flagged'}<p class="muted">Review means these patterns together are worth a look. It does not mean the mod is malware, and Berger will still start the game.</p>{/if}
            {/if}
            <div class="mono muted hash" title={e.sha512}>SHA-512 {e.sha512.slice(0, 32)}...</div>
            <div class="acts"><button class="btn" disabled={working === e.name} onclick={() => quarantine(e)}>Quarantine</button><span class="muted" style="font-size:12px">Moves it out of the mods folder. Nothing is deleted.</span></div>
          </div>
        {/if}
      </div>
    {/each}
  </div>

  {#if report?.quarantined?.length}
    <div class="qhead">In quarantine</div>
    <div class="list">
      {#each report.quarantined as q (q.stored)}
        <div class="row"><div class="line">
          <span class="name plain">{q.name}</span>
          <span class="muted st">{q.reason || 'moved by you'} · {fmtDate(q.at)}</span>
          <span style="flex:1"></span>
          <button class="btn" disabled={working === q.stored} onclick={() => restore(q)}>Restore</button>
        </div></div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .audit{display:flex;flex-direction:column;gap:10px;border-radius:var(--r-panel);border:1px solid var(--line)}
  .head{display:flex;justify-content:space-between;align-items:flex-start;gap:12px}
  .title{font-weight:500}
  .sub{font-size:12px;margin-top:2px}
  .acts{display:flex;align-items:center;gap:8px}
  .note{font-size:12px}
  .chips{display:flex;gap:8px;flex-wrap:wrap}
  .empty{font-size:13px;padding:6px 0}
  .list{display:flex;flex-direction:column;border-top:1px solid var(--line-faint)}
  .row{border-bottom:1px solid var(--line-faint)}
  .row.off .name{opacity:.6}
  .ib{display:block;width:22px;height:22px;padding:0;border:0;background:none;border-radius:5px;flex-shrink:0;cursor:pointer}
  .ib.review{box-shadow:0 0 0 2px var(--bad)}
  .line{display:flex;align-items:center;gap:10px;min-height:36px}
  .name{flex:0 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;background:none;border:0;padding:0;text-align:left;font-size:13px;color:var(--text-1)}
  .name.plain{cursor:default}
  .st{font-size:12px;white-space:nowrap}
  .size{margin-left:auto;font-size:12px}
  .inspect{padding:2px 0 12px 30px;display:flex;flex-direction:column;gap:8px;font-size:13px}
  .inspect p{margin:0}
  .facts{display:flex;gap:14px;flex-wrap:wrap;font-size:12px;color:var(--text-2)}
  .hit{border-left:2px solid var(--line-strong);padding:2px 0 2px 10px;display:flex;flex-direction:column;gap:2px;font-size:12px}
  .hit .cls{color:var(--text-2);overflow-wrap:anywhere}
  .hit .matched{color:var(--text-1);overflow-wrap:anywhere}
  .w{display:inline-block;padding:0 6px;border:1px solid var(--line-strong);border-radius:var(--r-ctl);font-size:11px;color:var(--text-2)}
  .w.high{border-color:var(--bad);color:var(--text-1)}
  .w.medium{border-color:var(--warn)}
  .hash{font-size:11px}
  .qhead{font-size:12px;color:var(--text-2);margin-top:6px}
</style>
