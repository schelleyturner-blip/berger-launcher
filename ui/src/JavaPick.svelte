<script>
  import { call } from './lib.js'
  let { value, onchange } = $props()
  let found = $state([])
  let scanning = $state(false)

  async function scan() {
    scanning = true
    try { found = await call('detect_java') } catch { found = [] }
    scanning = false
  }
  scan()
</script>

<div class="jp">
  <select class="in" value={value ?? ''} onchange={(e) => onchange(e.currentTarget.value || null)} aria-label="Java">
    <option value="">Automatic (right Java for each version)</option>
    {#each found as j}<option value={j.path}>Java {j.version}{j.managed ? ' (managed by Berger)' : ''}: {j.path}</option>{/each}
    {#if value && !found.some((j) => j.path === value)}<option {value}>{value}</option>{/if}
  </select>
  <div style="display:flex;gap:8px">
    <input class="in" style="flex:1" placeholder="Or paste the path to java.exe" value={value && !found.some((j) => j.path === value) ? value : ''} onchange={(e) => onchange(e.currentTarget.value.trim() || null)} aria-label="Custom Java path" />
    <button class="btn" onclick={scan} disabled={scanning}>{scanning ? 'Scanning...' : 'Rescan'}</button>
  </div>
</div>

<style>
  .jp{display:flex;flex-direction:column;gap:8px;width:420px}
  select{width:100%}
</style>
