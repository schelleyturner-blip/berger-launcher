<script>
  import { call, listen, onDrop } from './lib.js'
  import { say, ui } from './store.svelte.js'
  import Confirm from './Confirm.svelte'
  import { fmtShare, barWidth, fmtMs, fmtFps, fmtCount, sortRows, testable, defaultIsolate, toggleIsolate, looksLikeLink, startsFor, TICK_WORDS, changeText, sortIsolations, benchLine, MAX_ISOLATE } from './framecost.js'

  // Frame Cost for one pack. Tier 1 reads a Spark profile you give it. Tier 2 measures a throwaway copy of the pack.
  let { pack, accountId = null, onclose } = $props()

  let tick = $state(null)
  let source = $state(null) // { kind: 'file', path } | { kind: 'link', link }: where the report came from, so a thread change can read it again
  let link = $state('')
  let armed = $state(false)
  let reading = $state(false)
  let open = $state('') // the row whose drawer is open (one at a time)
  let tickError = $state('')

  let bench = $state(null)
  let probe = $state(null)
  let worlds = $state([])
  let world = $state('')
  let renderDistance = $state(12)
  let isolate = $state([])
  let chosen = $state(false) // the person has touched the mod list, so defaults stop replacing it
  let confirming = $state(false)
  let running = $state(false)
  let stopping = $state(false)
  let progress = $state(null)
  let benchError = $state('')
  let live = $state('')

  const rows = $derived(sortRows(tick?.rows ?? []))
  const pickable = $derived(testable(tick?.rows ?? []))
  const starts = $derived(startsFor(isolate))
  const canStart = $derived(!!probe?.installed && !!world && !running)

  async function init() {
    tick = (await call('tick_latest', { id: pack.id }).catch(() => null)) ?? null
    bench = (await call('bench_latest', { id: pack.id }).catch(() => null)) ?? null
    probe = await call('bench_probe_status', { id: pack.id }).catch((e) => ({ installed: false, path: '', blocked: String(e) }))
    worlds = (await call('bench_worlds', { id: pack.id }).catch(() => [])) ?? []
    world = worlds[0] ?? ''
    if (tick) isolate = defaultIsolate(tick.rows)
  }
  init()

  // ---- Tier 1 ----

  async function read(kind, thread) {
    reading = true
    tickError = ''
    try {
      const r = kind.kind === 'file'
        ? await call('tick_import_file', { id: pack.id, path: kind.path, thread: thread ?? null })
        : await call('tick_import_link', { id: pack.id, link: kind.link, thread: thread ?? null })
      tick = r
      source = kind
      open = ''
      if (!chosen) isolate = defaultIsolate(r.rows)
      live = `Read ${r.source_name}. ${r.rows.length} rows.`
    } catch (e) {
      tickError = String(e)
    }
    reading = false
  }
  const readLink = () => looksLikeLink(link) && read({ kind: 'link', link: link.trim() })
  const pickThread = (name) => source && read(source, name)

  // While armed, a file dropped on the window is read as a profile instead of being added to the pack.
  $effect(() => {
    ui.frameDrop = armed
    if (!armed) return
    let off
    onDrop(async (e) => {
      if (e.type !== 'drop') return
      armed = false
      const f = e.paths?.[0]
      if (f) read({ kind: 'file', path: f })
    }).then((f) => (off = f))
    return () => { off?.(); ui.frameDrop = false }
  })

  function rowKey(e, id) {
    if (e.key === 'Escape' && open === id) { open = ''; e.stopPropagation(); document.getElementById('fc-row-' + id)?.focus() }
  }
  function closeDrawer(id) {
    open = ''
    queueMicrotask(() => document.getElementById('fc-row-' + id)?.focus())
  }

  // ---- Tier 2 ----

  function flip(file) {
    chosen = true
    isolate = toggleIsolate(isolate, file)
  }

  $effect(() => {
    let off
    let dead = false
    listen('frame-cost-bench', (e) => {
      if (e.pack_id !== pack.id) return
      progress = e
      live = benchLine(e)
    }).then((f) => (dead ? f() : (off = f)))
    return () => { dead = true; off?.() }
  })

  async function start() {
    confirming = false
    running = true
    stopping = false
    benchError = ''
    progress = { message: 'Getting ready', done: 0, total: starts }
    try {
      const out = await call('bench_run', { id: pack.id, world, account: accountId, renderDistance: Number(renderDistance) || 12, isolate: $state.snapshot(isolate) })
      if (out?.status === 'cancelled') say('Measuring was cancelled. The copy was removed.')
      else if (out?.report) bench = out.report
    } catch (e) {
      benchError = String(e)
    }
    running = false
    stopping = false
    progress = null
  }
  async function stop() {
    stopping = true
    await call('bench_cancel', { id: pack.id }).catch(() => {})
  }
  const modName = (file) => pickable.find((r) => r.file === file)?.title ?? file.replace(/\.jar(\.disabled)?$/, '')
</script>

<div class="drawer fc" aria-label="Frame cost">
  <div class="head">
    <div>
      <div class="title">Frame Cost</div>
      <div class="muted sub">Which mods cost the most, from a profile you give Berger, and from a measured run on a copy.</div>
    </div>
    <button class="btn" onclick={onclose}>Close</button>
  </div>
  <div class="sr" role="status" aria-live="polite">{live}</div>

  <!-- tick:start -->
  <section class="part" aria-labelledby="fc-tick">
    <h2 id="fc-tick">{TICK_WORDS.title}</h2>
    <div class="muted sub">{TICK_WORDS.subtitle}</div>

    <div class="intake">
      <div class="fld">
        <label for="fc-link">Spark link</label>
        <div class="inline">
          <input id="fc-link" class="in mono" placeholder="https://spark.lucko.me/…" bind:value={link} onkeydown={(e) => e.key === 'Enter' && readLink()} />
          <button class="btn" disabled={reading || !looksLikeLink(link)} onclick={readLink}>Read link</button>
        </div>
      </div>
      <div class="fld">
        <span class="lab">Or a file</span>
        <button class="btn" class:on={armed} aria-pressed={armed} disabled={reading} onclick={() => (armed = !armed)}>{armed ? 'Now drop the file here…' : 'Choose a file'}</button>
      </div>
    </div>
    <div class="muted small">Berger reads Spark exports (.json or .sparkprofile) and Minecraft debug reports. Nothing is sent anywhere. A link is fetched once and kept on this computer.</div>
    {#if reading}<div class="muted small" role="status">Reading the profile…</div>{/if}
    {#if tickError}<div class="err small" role="alert">{tickError}</div>{/if}

    {#if !tick}
      <div class="muted empty">{TICK_WORDS.empty}</div>
    {:else}
      <div class="meta tnum">
        <span>{tick.source_name}</span>
        <span>{fmtCount(tick.samples)} samples</span>
        {#if tick.duration_s}<span>{tick.duration_s} s</span>{/if}
        <span>{fmtShare(tick.idle_share)} waiting</span>
      </div>
      {#if tick.threads.length > 1}
        <div class="fld">
          <label for="fc-thread">Thread</label>
          <select id="fc-thread" class="in" value={tick.thread} onchange={(e) => pickThread(e.currentTarget.value)} disabled={reading || !source}>
            {#each tick.threads as t}<option value={t.name}>{t.name}</option>{/each}
          </select>
        </div>
      {/if}
      {#each tick.notes as n}<div class="muted small">{n}</div>{/each}

      <div class="table" role="list" aria-label="Tick cost by mod">
        <div class="thead" aria-hidden="true"><span>Mod</span><span>Share</span><span class="r">Samples</span></div>
        {#each rows as r (r.id)}
          <div class="trow" class:low={r.confidence === 'low'} role="listitem">
            <button id="fc-row-{r.id}" class="rowbtn" aria-expanded={open === r.id} aria-controls="fc-d-{r.id}" onclick={() => (open = open === r.id ? '' : r.id)} onkeydown={(e) => rowKey(e, r.id)}>
              <span class="nm">{r.title}{#if r.confidence === 'low'} <span class="chip">{TICK_WORDS.low}</span>{/if}</span>
              <span class="shr"><span class="track" aria-hidden="true"><i style="width:{barWidth(r.share)}"></i></span><span class="tnum pct">{fmtShare(r.share)}</span></span>
              <span class="tnum r muted">{fmtCount(r.samples)}</span>
            </button>
            {#if open === r.id}
              <div class="dr" id="fc-d-{r.id}" role="region" aria-label="{r.title} details" onkeydown={(e) => rowKey(e, r.id)}>
                <dl class="facts tnum">
                  {#if r.file}<div><dt>File</dt><dd class="mono">{r.file}</dd></div>{/if}
                  <div><dt>Share</dt><dd>{fmtShare(r.share)}</dd></div>
                  <div><dt>Samples</dt><dd>{fmtCount(r.samples)}</dd></div>
                  <div><dt>Confidence</dt><dd>{r.confidence === 'low' ? 'Low, fewer than 200 samples' : 'Enough samples'}</dd></div>
                </dl>
                {#if r.hot.length}
                  <div class="muted small">Where its time went</div>
                  <ul class="hot">{#each r.hot as h}<li><span class="mono nm2">{h.name}</span><span class="tnum muted">{h.ms.toFixed(1)} ms</span></li>{/each}</ul>
                {/if}
                <div><button class="btn" onclick={() => closeDrawer(r.id)}>Close drawer</button></div>
              </div>
            {/if}
          </div>
        {/each}
      </div>

      {#if tick.groups.length}
        <div class="groups tnum">
          {#each tick.groups as g}<span><b>{fmtShare(g.share)}</b> {g.name === 'Not matched to a mod' ? TICK_WORDS.unmatched : g.name}</span>{/each}
        </div>
      {/if}
      <div class="muted small">{TICK_WORDS.idle} {tick.footnote}</div>
    {/if}
  </section>
  <!-- tick:end -->

  <!-- measured:start -->
  <section class="part" aria-labelledby="fc-bench">
    <h2 id="fc-bench">Measured fps</h2>
    <div class="muted sub">Real frame times from a throwaway copy of this pack. Your pack and worlds are never touched, and the copy is deleted afterwards.</div>

    {#if probe?.blocked}
      <div class="muted small">{probe.blocked}</div>
    {:else if probe && !probe.installed}
      <div class="note">
        <p>Berger Probe is the small mod that records frame times. It is not installed yet.</p>
        <p class="muted">Build it from the probe folder in the Berger repository, or run the "Build Berger Probe" workflow on GitHub, then put <span class="mono">berger-probe-fabric.jar</span> here:</p>
        <p class="mono path">{probe.path}</p>
      </div>
    {:else if probe}
      {#if worlds.length === 0}
        <div class="muted small">This pack has no world to measure in. Play it once and make a world first.</div>
      {:else}
        <div class="intake">
          <div class="fld">
            <label for="fc-world">World to copy</label>
            <select id="fc-world" class="in" bind:value={world} disabled={running}>{#each worlds as w}<option value={w}>{w}</option>{/each}</select>
          </div>
          <div class="fld">
            <label for="fc-rd">Render distance</label>
            <input id="fc-rd" class="in num tnum" type="number" min="2" max="32" bind:value={renderDistance} disabled={running} />
          </div>
        </div>

        <fieldset class="picks" disabled={running}>
          <legend>Take out one mod at a time and measure again <span class="muted">(up to {MAX_ISOLATE})</span></legend>
          {#if pickable.length === 0}
            <div class="muted small">Read a Spark profile above to choose from the costliest mods. Without one, only the full pack is measured.</div>
          {/if}
          {#each pickable as r (r.file)}
            <label class="pick"><input type="checkbox" checked={isolate.includes(r.file)} disabled={!isolate.includes(r.file) && isolate.length >= MAX_ISOLATE} onchange={() => flip(r.file)} /> <span>{r.title}</span> <span class="tnum muted">{fmtShare(r.share)} tick cost</span></label>
          {/each}
        </fieldset>

        <div class="runbar">
          {#if running}
            <span class="muted small tnum">{benchLine(progress)}</span>
            <button class="btn" disabled={stopping} onclick={stop}>{stopping ? 'Stopping…' : 'Cancel'}</button>
          {:else}
            <button class="btn primary" disabled={!canStart} onclick={() => (confirming = true)}>Start measuring</button>
            <span class="muted small tnum">{starts} {starts === 1 ? 'game start' : 'game starts'}, a few minutes each</span>
          {/if}
        </div>
      {/if}
    {/if}
    {#if benchError}<div class="err small" role="alert">{benchError}</div>{/if}

    {#if bench}
      <div class="meta tnum"><span>{bench.world}</span><span>render distance {bench.render_distance}</span><span>{bench.mc_version} {bench.loader}</span></div>
      <div class="table" role="table" aria-label="Measured fps">
        <div class="thead res" role="row"><span role="columnheader">Run</span><span class="r" role="columnheader">fps</span><span class="r" role="columnheader">p50</span><span class="r" role="columnheader">p95</span><span class="r" role="columnheader">p99</span><span role="columnheader">Change</span></div>
        <div class="trow res tnum" role="row">
          <span role="cell">Full pack</span>
          {#if bench.baseline.status === 'ok'}
            <span class="r" role="cell">{fmtFps(bench.baseline.fps_avg)}</span><span class="r" role="cell">{fmtMs(bench.baseline.p50_ms)}</span><span class="r" role="cell">{fmtMs(bench.baseline.p95_ms)}</span><span class="r" role="cell">{fmtMs(bench.baseline.p99_ms)}</span><span class="muted" role="cell">Baseline</span>
          {:else}<span class="err wide" role="cell">{bench.baseline.error}</span>{/if}
        </div>
        {#each sortIsolations(bench.isolations) as iso (iso.file)}
          <div class="trow res tnum" role="row">
            <span role="cell">Without {iso.title}</span>
            {#if iso.measure.status === 'ok'}
              <span class="r" role="cell">{fmtFps(iso.measure.fps_avg)}</span><span class="r" role="cell">{fmtMs(iso.measure.p50_ms)}</span><span class="r" role="cell">{fmtMs(iso.measure.p95_ms)}</span><span class="r" role="cell">{fmtMs(iso.measure.p99_ms)}</span><span role="cell">{changeText(iso)}</span>
            {:else}<span class="muted wide" role="cell">{iso.measure.error}</span>{/if}
          </div>
        {/each}
      </div>
      {#each bench.notes as n}<div class="muted small">{n}</div>{/each}
      <div class="muted small">Median of three 20 second passes after warm-up, in a fixed world, time and weather. p95 and p99 are the slowest 5% and 1% of frames.</div>
    {/if}
  </section>
  <!-- measured:end -->
</div>

{#if confirming}
  <Confirm title="Measure {pack.name}?" confirmLabel="Start measuring" oncancel={() => (confirming = false)} onconfirm={start}>
    <p style="margin:0">Berger makes a temporary copy of <b>{pack.name}</b> and of the world <b>{world}</b>, starts the game in the copy {starts === 1 ? 'once' : starts + ' times'}, and deletes the copy when it is done.</p>
    <ul class="plain">
      <li>Your pack and your worlds are only read.</li>
      {#if isolate.length}<li>After the full pack, it turns off {isolate.map(modName).join(', ')} one at a time. A mod other mods need may stop the game from starting, and gets no number.</li>{/if}
      <li>You can cancel at any time. The game is closed and the copy removed.</li>
    </ul>
  </Confirm>
{/if}

<style>
  .fc{display:flex;flex-direction:column;gap:18px;border-radius:var(--r-panel);border:1px solid var(--line)}
  .head{display:flex;justify-content:space-between;align-items:flex-start;gap:12px}
  .title{font-weight:500}
  h2{font-size:14px;font-weight:500;margin:0}
  .sub{font-size:12px;margin-top:2px}
  h2 + .sub{margin-top:-6px}
  .small{font-size:12px}
  .part{display:flex;flex-direction:column;gap:10px;padding-top:14px;border-top:1px solid var(--line-faint)}
  .part:first-of-type{border-top:0;padding-top:0}
  .sr{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)}
  .intake{display:flex;gap:16px;flex-wrap:wrap;align-items:flex-end}
  .fld{display:flex;flex-direction:column;align-items:flex-start;justify-content:flex-start;gap:4px;min-width:0;padding:0;border:0}
  .fld label,.fld .lab{font-size:12px;color:var(--text-2)}
  .inline{display:flex;gap:8px}
  .inline input{width:300px;max-width:100%}
  .empty{font-size:13px;max-width:60ch}
  .err{color:var(--bad)}
  .meta{display:flex;gap:14px;flex-wrap:wrap;font-size:12px;color:var(--text-2)}
  .note{font-size:13px;border-left:2px solid var(--line-strong);padding-left:10px}
  .note p{margin:0 0 6px}
  .path{overflow-wrap:anywhere;font-size:12px}
  .table{display:flex;flex-direction:column;border-top:1px solid var(--line-faint)}
  .thead,.trow.res,.rowbtn{display:grid;grid-template-columns:minmax(0,1.4fr) minmax(0,2fr) 90px;gap:12px;align-items:center}
  .thead{font-size:11px;color:var(--text-3);padding:6px 0;border-bottom:1px solid var(--line-faint)}
  .thead.res,.trow.res{grid-template-columns:minmax(0,1.6fr) 70px 80px 80px 80px minmax(0,1.4fr)}
  .r{text-align:right}
  .trow{border-bottom:1px solid var(--line-faint)}
  .trow.res{min-height:36px;font-size:13px}
  .trow.res .wide{grid-column:2 / -1}
  .rowbtn{width:100%;min-height:36px;background:none;border:0;padding:0;text-align:left;font-size:13px;color:var(--text-1);cursor:pointer}
  .rowbtn:focus-visible{outline:2px solid var(--accent-ring);outline-offset:1px}
  .trow.low .rowbtn{opacity:.6}
  .nm{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .shr{display:flex;align-items:center;gap:10px}
  .track{flex:1;height:4px;background:var(--line);border-radius:2px;overflow:hidden}
  .track i{display:block;height:100%;background:var(--accent);transition:width var(--t-drawer) var(--ease)}
  .trow.low .track i{background:var(--text-3)}
  .pct{width:52px;text-align:right}
  .dr{padding:4px 0 12px 12px;display:flex;flex-direction:column;gap:8px;font-size:13px;border-top:1px solid var(--line-faint)}
  .facts{display:flex;gap:20px;flex-wrap:wrap;margin:0;font-size:12px}
  .facts div{display:flex;flex-direction:column;gap:2px}
  .facts dt{color:var(--text-3)}
  .facts dd{margin:0}
  .hot{list-style:none;margin:0;padding:0;display:flex;flex-direction:column}
  .hot li{display:flex;justify-content:space-between;gap:12px;padding:3px 0;border-bottom:1px solid var(--line-faint);font-size:12px}
  .nm2{overflow-wrap:anywhere}
  .groups{display:flex;gap:18px;flex-wrap:wrap;font-size:12px;color:var(--text-2)}
  .groups b{font-weight:500;color:var(--text-1)}
  .picks{border:0;padding:0;margin:0;display:flex;flex-direction:column;gap:6px}
  .picks legend{font-size:12px;color:var(--text-2);padding:0;margin-bottom:6px}
  .pick{display:flex;align-items:center;gap:8px;font-size:13px;min-height:28px}
  .runbar{display:flex;align-items:center;gap:12px;flex-wrap:wrap}
</style>
