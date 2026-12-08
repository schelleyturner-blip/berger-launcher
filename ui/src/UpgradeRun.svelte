<script>
  import { call, listen, fmtSize } from './lib.js'
  import { say, setBar } from './store.svelte.js'
  import { blankStages, applyEvent, pct, stateLabel, stateDot, verdictLabel } from './upgrade.js'
  import Confirm from './Confirm.svelte'
  // Runs one upgrade and shows it. `start` is { target, options, test }. The original pack is only ever read.
  let { pack, start, onexit, onopen } = $props()

  let stages = $state(blankStages(start.test))
  let phase = $state('running') // running | done | stopped
  let stopping = $state(false)
  let newId = $state('')
  let report = $state(null)
  let failure = $state('')
  let cancelled = $state(false)
  let testing = $state(false)
  let confirmDelete = $state(false)
  let deleting = $state(false)
  let live = $state('')

  const current = $derived(stages.find((s) => s.state === 'running') ?? stages.find((s) => s.state === 'pending'))

  // The listener is attached before the upgrade starts, so no early event is missed.
  $effect(() => {
    let un
    let dead = false
    listen('upgrade-run', (e) => {
      if (e.source_id !== pack.id) return
      if (e.new_id) newId = e.new_id
      stages = applyEvent(stages, e)
      if (e.state !== 'running') live = `${e.name}: ${e.message || e.state}`
    }).then((u) => {
      if (dead) return u()
      un = u
      run()
    })
    return () => { dead = true; un?.() }
  })
  $effect(() => { setBar('upgrade', {}) })

  async function run() {
    phase = 'running'
    stopping = false
    failure = ''
    cancelled = false
    try {
      const r = await call('upgrade_run', { id: pack.id, target: start.target, options: start.options })
      newId = r.new_id
      if (r.status === 'cancelled') { cancelled = true; phase = 'stopped'; return }
      report = r.report
      phase = 'done'
      if (start.test) await testLaunch()
    } catch (e) {
      failure = String(e)
      phase = 'stopped'
      // The new pack, if one was made, is found by the screen behind this one.
      const left = (await call('upgrade_incomplete').catch(() => [])) ?? []
      newId = left.find((i) => i.source_id === pack.id)?.new_id ?? newId
    }
  }

  async function testLaunch() {
    testing = true
    stages = stages.map((s, i) => (i === 7 ? { ...s, state: 'running', message: 'Starting the game. It is stopped after 120 seconds.' } : s))
    try {
      const t = await call('upgrade_test_launch', { newId, account: null, secs: 120 })
      stages = stages.map((s, i) => (i === 7 ? { ...s, state: t.passed ? 'done' : 'failed', message: t.outcome } : s))
      report = { ...report, test_launch: t }
    } catch (e) {
      stages = stages.map((s, i) => (i === 7 ? { ...s, state: 'failed', message: String(e) } : s))
    }
    testing = false
  }

  async function stop() {
    stopping = true
    await call('upgrade_cancel', { id: pack.id })
  }

  async function remove() {
    deleting = true
    try {
      await call('upgrade_rollback', { newId })
      say(`Deleted ${name}. ${pack.name} was not touched.`)
      confirmDelete = false
      onexit(true)
    } catch (e) { say(String(e), true); confirmDelete = false }
    deleting = false
  }

  const name = $derived(report?.new_pack?.name ?? `the unfinished pack`)
  const out = $derived(report?.outcome)
  const bad = $derived(report?.checks?.filter((c) => !c.ok) ?? [])
</script>

<section class="page" aria-busy={phase === 'running'}>
  <div>
    <h1>{phase === 'done' ? 'Upgrade finished' : phase === 'stopped' ? (cancelled ? 'Upgrade stopped' : 'Upgrade did not finish') : `Upgrading to ${start.target}`}</h1>
    <div class="meta tnum" style="margin-top:4px">{pack.name} stays exactly as it is. The upgraded pack is a new pack.</div>
  </div>

  <div class="sr" role="status" aria-live="polite">{live}</div>
  {#if failure}<div class="err" role="alert">{failure}</div>{/if}

  <ol class="panel stages" aria-label="Upgrade stages">
    {#each stages as s, i}
      <li class="st" class:cur={s === current && phase === 'running'}>
        <span class="sdot {stateDot[s.state]}" aria-hidden="true"></span>
        <span class="n">{s.name}</span>
        <span class="msg meta">{s.message}</span>
        <span class="state meta">{stateLabel[s.state]}</span>
        {#if pct(s) !== null}<div class="bar span" role="progressbar" aria-label="{s.name} progress" aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct(s)}><i style="width:{pct(s)}%"></i></div>{/if}
      </li>
    {/each}
  </ol>

  {#if phase === 'done' && report}
    <div class="panel pad">
      <div class="sum tnum"><b>{name}</b> is ready. {out.installed} mods were downloaded and checked{report.worlds.length ? `, ${report.worlds.length} ${report.worlds.length === 1 ? 'world was' : 'worlds were'} backed up and copied` : ''}.</div>
      <dl class="counts">
        <div><dt class="kicker">Installed</dt><dd class="tnum">{out.installed}</dd></div>
        <div><dt class="kicker">Left out</dt><dd class="tnum">{report.mods_skipped.length}</dd></div>
        <div><dt class="kicker">Checks passed</dt><dd class="tnum">{report.checks.filter((c) => c.ok).length} of {report.checks.length}</dd></div>
        <div><dt class="kicker">Matches preview</dt><dd>{report.counts_match_preview ? 'Yes' : 'No'}</dd></div>
      </dl>
      {#if report.mods_skipped.length}
        <details class="skip">
          <summary>{report.mods_skipped.length} {report.mods_skipped.length === 1 ? 'mod was' : 'mods were'} not copied</summary>
          <ul>{#each report.mods_skipped as m}<li><b>{m.title}</b> <span class="meta">{verdictLabel[m.verdict === 'NoTarget' ? 'no_target' : m.verdict] ?? ''}. {m.reason}</span></li>{/each}</ul>
        </details>
      {/if}
      {#each report.warnings as w}<div class="meta warnx">{w}</div>{/each}
      {#if report.test_launch}<div class="meta">Test launch: {report.test_launch.outcome}</div>{/if}
      <div class="meta">Full details are saved as upgrade-report.json inside the new pack. Worlds were backed up first to {report.world_backup?.path ?? 'nowhere (this pack has no worlds)'}.</div>
    </div>
  {/if}

  {#if phase === 'stopped'}
    <div class="panel pad">
      <div>{cancelled ? 'You stopped the upgrade.' : 'The upgrade stopped before it finished.'} The unfinished pack is marked <span class="chip warn">incomplete</span> in your library, and {pack.name} was not changed.</div>
      <div class="meta">Resume carries on from where it stopped: finished steps and downloaded mods are not repeated.</div>
    </div>
  {/if}

  <div class="actions">
    {#if phase === 'running'}
      <button class="btn" disabled={stopping} onclick={stop}>{stopping ? 'Stopping after this file...' : 'Cancel upgrade'}</button>
      <span class="grow"></span>
      <span class="meta">{current ? `${current.name}...` : ''}</span>
    {:else if phase === 'done'}
      <button class="btn bad" disabled={testing} onclick={() => (confirmDelete = true)}>Roll back</button>
      <span class="grow"></span>
      <button class="btn" onclick={() => onexit(false)}>Back to Upgrade Center</button>
      <button class="btn primary lg" disabled={testing} onclick={() => onopen(newId)}>Open {name}</button>
    {:else}
      <button class="btn" onclick={() => onexit(false)}>Keep it for now</button>
      <span class="grow"></span>
      {#if newId}<button class="btn bad" onclick={() => (confirmDelete = true)}>Delete unfinished pack</button>{/if}
      <button class="btn primary lg" onclick={run}>Resume upgrade</button>
    {/if}
  </div>
</section>

{#if confirmDelete}
  <Confirm title={phase === 'done' ? `Roll back to ${pack.name}?` : 'Delete the unfinished pack?'} confirmLabel={phase === 'done' ? `Delete ${name}` : 'Delete unfinished pack'} danger busy={deleting} oncancel={() => (confirmDelete = false)} onconfirm={remove}>
    <p style="margin:0">This deletes <b>{name}</b> and the world backup Berger made for it. {pack.name} is not touched and keeps all of its worlds and mods.</p>
    <p style="margin:0">This cannot be undone.</p>
  </Confirm>
{/if}

<style>
  .stages{list-style:none;margin:0;padding:4px 0;display:flex;flex-direction:column}
  .st{display:grid;grid-template-columns:8px 190px minmax(0,1fr) 72px;gap:12px;align-items:center;min-height:36px;padding:0 16px;font-size:13px;border-bottom:1px solid var(--line-faint)}
  .st:last-child{border-bottom:0}
  .st.cur{background:var(--bg-hover)}
  .n{font-weight:500}
  .msg{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .state{text-align:right}
  .span{grid-column:2 / -1;margin-bottom:8px}
  .pad{padding:16px 20px;display:flex;flex-direction:column;gap:12px}
  .counts{display:flex;gap:32px;margin:0}
  .counts dd{margin:0;font-size:20px;line-height:28px}
  .counts dt{margin:0}
  .skip ul{margin:8px 0 0;padding-left:20px;display:flex;flex-direction:column;gap:4px;font-size:13px}
  .skip summary{cursor:pointer;font-size:13px}
  .warnx{color:var(--warn)}
  .sr{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)}
  .actions{position:sticky;bottom:0;margin:auto -32px 0;padding:12px 32px;display:flex;align-items:center;gap:8px;background:var(--bg-base);border-top:1px solid var(--line)}
  .grow{flex:1}
  @media (prefers-reduced-motion:reduce){.bar i{transition:none}}
</style>
