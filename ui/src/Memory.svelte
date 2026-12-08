<script>
  // Memory slider. Goes amber past half the computer's RAM and red past 80%, like the Helios launcher.
  let { value, total, recommended = null, onchange } = $props()
  const max = $derived(Math.max(2048, Math.floor((total * 0.9) / 256) * 256))
  const level = $derived(value > total * 0.8 ? 'bad' : value > total * 0.5 ? 'warn' : 'ok')
  const note = { bad: 'Over 80% of your RAM. The game or Windows may stall.', warn: 'More than half your RAM. More is not always faster.', ok: '' }
</script>

<div class="mem">
  <div class="row">
    <input type="range" min="1024" {max} step="256" {value} oninput={(e) => onchange(+e.currentTarget.value)} aria-label="Memory" />
    <input class="in num" type="number" min="1024" step="256" {value} onchange={(e) => onchange(Math.max(512, Math.round(+e.currentTarget.value || 4096)))} aria-label="Memory in MB" />
    <span class="muted">MB</span>
  </div>
  <div class="row small">
    <span class="lvl {level}">{(value / 1024).toFixed(1)} GB of {(total / 1024).toFixed(0)} GB</span>
    {#if recommended && recommended !== value}<button class="btn" onclick={() => onchange(recommended)}>Use recommended {(recommended / 1024).toFixed(1)} GB</button>{/if}
  </div>
  {#if note[level]}<div class="note {level}">{note[level]}</div>{/if}
</div>

<style>
  .mem{display:flex;flex-direction:column;gap:6px;width:360px}
  .row{display:flex;align-items:center;gap:10px}
  .row.small{justify-content:space-between;font-size:12px}
  input[type=range]{flex:1;accent-color:var(--text-1)}
  .lvl.ok,.lvl.warn{color:var(--text-1)} .note.warn{color:var(--text-2)} .lvl.bad,.note.bad{color:var(--bad)}
  .note{font-size:12px}
</style>
