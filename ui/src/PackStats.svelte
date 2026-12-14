<script>
  import { call } from './lib.js'
  import { summarize, forPack, lastWeeks, hm, dayNames, hourLabel } from './stats.js'

  // A small line of numbers and a twelve week chart for one pack. Shows nothing until the pack has been played with this version.
  let { pack, ontimeline } = $props()
  let mine = $state([])
  call('play_sessions').then((s) => (mine = forPack(s ?? [], pack.id))).catch(() => {})
  const sum = $derived(mine.length ? summarize(mine) : null)
  const weeks = $derived(sum ? lastWeeks(sum, 12) : [])
  const max = $derived(Math.max(1, ...weeks.map((w) => w.secs)))
</script>

{#if sum}
  <div class="card ps">
    <div class="facts">
      <div><span class="k">THIS PACK</span><span class="v mono">{hm(Math.max(pack.playtime_secs ?? 0, sum.total))}</span></div>
      <div><span class="k">SESSIONS</span><span class="v mono">{sum.count}</span></div>
      <div><span class="k">AVERAGE</span><span class="v mono">{hm(sum.total / sum.count)}</span></div>
      <div><span class="k">USUALLY</span><span class="v">{dayNames[sum.busiestWeekday].slice(0, 3)} {hourLabel(sum.busiestHour)}</span></div>
    </div>
    <div class="spark" role="img" aria-label="Hours played in each of the last twelve weeks">
      {#each weeks as w}<i title={hm(w.secs)} style="height:{Math.max(w.secs ? 6 : 2, (w.secs / max) * 100)}%"></i>{/each}
    </div>
    <button class="btn" onclick={ontimeline}>All packs</button>
  </div>
{/if}

<style>
  .ps{display:flex;align-items:center;gap:20px;padding:10px 16px}
  .facts{display:flex;gap:24px;flex:1;flex-wrap:wrap}
  .facts>div{display:flex;flex-direction:column;gap:2px}
  .k{font-size:10px;letter-spacing:.08em;color:var(--text-2)}
  .v{font-size:14px}
  .spark{display:flex;align-items:flex-end;gap:3px;height:34px;width:120px;flex-shrink:0}
  .spark i{flex:1;background:var(--accent);border-radius:2px 2px 0 0;display:block}
</style>
