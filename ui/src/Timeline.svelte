<script>
  import { call } from './lib.js'
  import { summarize, lastDays, lastWeeks, hm, hourLabel, dayNames, dayDate } from './stats.js'

  // Every pack together: how much you play, which packs, and when. Drawn from the session log Berger keeps.
  let { packs = [] } = $props()
  let sessions = $state(null)
  call('play_sessions').then((s) => (sessions = s ?? [])).catch(() => (sessions = []))

  const sum = $derived(sessions ? summarize(sessions) : null)
  const days = $derived(sum ? lastDays(sum, 84) : [])
  const weeks = $derived(sum ? lastWeeks(sum, 12) : [])
  const maxPack = $derived(sum?.byPack[0]?.secs || 1)
  const maxWeek = $derived(Math.max(1, ...weeks.map((w) => w.secs)))
  const maxHeat = $derived(Math.max(1, ...days.map((d) => d.secs)))
  const nameOf = (p) => packs.find((x) => x.id === p.id)?.name ?? p.name
  const fmtDay = (n) => dayDate(n).toLocaleDateString(undefined, { month: 'short', day: 'numeric', timeZone: 'UTC' })
  const since = $derived(sum?.first ? new Date(sum.first * 1000).toLocaleDateString(undefined, { month: 'long', day: 'numeric', year: 'numeric' }) : '')
  // Weeks are columns, days are rows, so the grid reads like a calendar. The first column starts on the weekday 84 days ago.
  const lead = $derived(days.length ? (((days[0].day + 4) % 7) + 7) % 7 : 0)
  const cells = $derived([...Array(lead).fill(null), ...days])
  const level = (s) => (s <= 0 ? 0 : Math.min(4, Math.ceil((s / maxHeat) * 4)))
</script>

<section class="page">
  <h1>Timeline</h1>
  <div class="muted lede">When you play, and what you play. Berger only keeps the times, never what happened in the game.</div>

  {#if !sessions}
    <div class="muted">Loading...</div>
  {:else if !sessions.length}
    <div class="card empty">Nothing here yet. The timeline fills in as you play, starting from this version of Berger.</div>
  {:else}
    <div class="label">AT A GLANCE</div>
    <div class="spec">
      <div><span class="k">TOTAL TIME</span><span class="v mono">{hm(sum.total)}</span></div>
      <div><span class="k">SESSIONS</span><span class="v mono">{sum.count}</span></div>
      <div><span class="k">AVERAGE SESSION</span><span class="v mono">{hm(sum.total / Math.max(1, sum.count))}</span></div>
      <div><span class="k">LONGEST SESSION</span><span class="v mono">{hm(sum.longest.secs)}</span></div>
      <div><span class="k">FAVORITE PACK</span><span class="v">{nameOf(sum.byPack[0])}</span></div>
      <div><span class="k">BUSIEST DAY</span><span class="v">{dayNames[sum.busiestWeekday]}</span></div>
      <div><span class="k">BUSIEST HOUR</span><span class="v mono">{hourLabel(sum.busiestHour)}</span></div>
      <div><span class="k">DAYS IN A ROW</span><span class="v mono">{sum.streak}</span></div>
    </div>
    {#if since}<div class="muted small">Counting since {since}.</div>{/if}

    <div class="label">LAST 12 WEEKS</div>
    <div class="card">
      <div class="bars" role="img" aria-label="Hours played in each of the last twelve weeks">
        {#each weeks as w, i}
          <div class="col" title="{hm(w.secs)}"><i style="height:{Math.max(w.secs ? 4 : 1, (w.secs / maxWeek) * 100)}%"></i><span class="mono">{i === 11 ? 'now' : ''}</span></div>
        {/each}
      </div>
    </div>

    <div class="label">EVERY DAY</div>
    <div class="card">
      <div class="cal" role="img" aria-label="A square for each of the last twelve weeks of days, darker when you played more">
        {#each cells as c}
          {#if c}<i class="l{level(c.secs)}" title="{fmtDay(c.day)}: {c.secs ? hm(c.secs) : 'no play'}"></i>{:else}<i class="gap"></i>{/if}
        {/each}
      </div>
    </div>

    <div class="label">WHEN YOU PLAY</div>
    <div class="card two">
      <div>
        <div class="muted small">By day of the week</div>
        {#each dayNames as n, i}
          <div class="row"><span class="nm">{n.slice(0, 3)}</span><span class="bar"><i style="width:{(sum.weekday[i] / Math.max(1, ...sum.weekday)) * 100}%"></i></span><span class="mono val">{hm(sum.weekday[i])}</span></div>
        {/each}
      </div>
      <div>
        <div class="muted small">By time of day</div>
        <div class="hours" role="img" aria-label="Time played in each hour of the day">
          {#each sum.hour as s, h}<div class="hc" title="{hourLabel(h)}: {hm(s)}"><i style="height:{Math.max(s ? 4 : 1, (s / Math.max(1, ...sum.hour)) * 100)}%"></i></div>{/each}
        </div>
        <div class="axis mono"><span>12 AM</span><span>6 AM</span><span>12 PM</span><span>6 PM</span></div>
      </div>
    </div>

    <div class="label">PACKS</div>
    <div class="card packs">
      {#each sum.byPack as p (p.id)}
        <div class="row"><span class="nm wide">{nameOf(p)}</span><span class="bar"><i style="width:{(p.secs / maxPack) * 100}%"></i></span><span class="mono val">{hm(p.secs)}</span></div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .lede{margin:4px 0 16px}
  .small{font-size:12px}
  .label{margin:20px 0 8px}
  .card{padding:14px 16px}
  .empty{padding:20px}
  .spec{display:grid;grid-template-columns:repeat(4,1fr);border:1px solid var(--line);border-radius:8px;background:var(--bg-raised);overflow:hidden}
  .spec>div{display:flex;flex-direction:column;gap:4px;padding:12px 14px;border-right:1px solid var(--line-faint);border-bottom:1px solid var(--line-faint)}
  .spec .k{font-size:10px;letter-spacing:.08em;color:var(--text-3, var(--text-2))}
  .spec .v{font-size:15px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .bars{display:flex;gap:12px;align-items:flex-end;height:96px}
  .col{flex:1;display:flex;flex-direction:column;justify-content:flex-end;align-items:center;height:100%;gap:4px}
  .col i{display:block;width:100%;max-width:44px;background:var(--accent);border-radius:3px 3px 0 0;min-height:1px}
  .col span{font-size:10px;color:var(--text-2);height:12px}
  .cal{display:grid;grid-auto-flow:column;grid-template-rows:repeat(7,20px);grid-auto-columns:20px;gap:5px}
  .cal i{display:block;border-radius:3px;background:var(--bg-base);border:1px solid var(--line-faint)}
  .cal i.gap{border:0;background:none}
  .cal i.l1{background:color-mix(in srgb,var(--accent) 25%,var(--bg-base))}
  .cal i.l2{background:color-mix(in srgb,var(--accent) 50%,var(--bg-base))}
  .cal i.l3{background:color-mix(in srgb,var(--accent) 75%,var(--bg-base))}
  .cal i.l4{background:var(--accent)}
  .two{display:grid;grid-template-columns:1fr 1fr;gap:24px}
  .row{display:flex;align-items:center;gap:10px;padding:3px 0}
  .nm{width:32px;font-size:12px;color:var(--text-2)}
  .nm.wide{width:140px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:var(--text-1);font-size:13px}
  .bar{flex:1;height:8px;background:var(--bg-base);border-radius:4px;overflow:hidden}
  .bar i{display:block;height:100%;background:var(--accent);border-radius:4px}
  .val{width:80px;text-align:right;font-size:12px;color:var(--text-2)}
  .hours{display:flex;gap:2px;align-items:flex-end;height:96px;margin-top:8px}
  .hc{flex:1;height:100%;display:flex;align-items:flex-end}
  .hc i{display:block;width:100%;background:var(--accent);border-radius:2px 2px 0 0}
  .axis{display:flex;justify-content:space-between;font-size:10px;color:var(--text-2);margin-top:4px}
  @media (max-width:760px){.spec{grid-template-columns:repeat(2,1fr)}.two{grid-template-columns:1fr}}
</style>
