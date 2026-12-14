<script>
  import Mascot from './Mascot.svelte'
  import { say } from './store.svelte.js'

  // Shown when a game closes with an error. It says what Berger found in plain words and offers the next step.
  let { pack, code, info, onlogs, onhealth, onclose } = $props()
  const findings = $derived(info?.findings ?? [])
  const suspects = $derived(info?.suspects ?? [])
  const lines = $derived(info?.key_lines ?? [])
  const nothing = $derived(!findings.length && !suspects.length && !lines.length)

  async function copy() {
    try { await navigator.clipboard.writeText(info?.report || `${pack.name} closed with code ${code}.`); say('Report copied. Paste it wherever you are asking for help.') } catch { say('Could not copy.', true) }
  }
  function key(e) { if (e.key === 'Escape') onclose() }
</script>

<svelte:window onkeydown={key} />
<div class="scrim back" role="presentation" onclick={onclose}>
  <div class="modal box" role="alertdialog" aria-modal="true" aria-labelledby="cw-t" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="top">
      <Mascot face="sad" size={72} label="The Berger mascot looking sorry that the game crashed" />
      <div>
        <h2 id="cw-t">{pack.name} closed with an error</h2>
        <div class="muted">Exit code {code}. This is not your fault. Here is what Berger found.</div>
      </div>
    </div>

    {#if nothing}
      <div class="card">Berger could not find a reason in the logs. Open the full log to look yourself, or copy the report to ask someone for help.</div>
    {/if}

    {#each findings as f}
      <div class="card"><b>{f.title}</b><div class="muted pre">{f.detail}</div></div>
    {/each}

    {#if lines.length}
      <details>
        <summary>Lines from the log</summary>
        <pre class="log">{lines.join('\n')}</pre>
      </details>
    {/if}

    <div class="row">
      <button class="btn primary" onclick={onlogs}>Open the full log</button>
      {#if suspects.length || findings.some((f) => /mod|depend/i.test(f.title))}<button class="btn" onclick={onhealth}>Find the crashing mod</button>{/if}
      <button class="btn" onclick={copy}>Copy report</button>
      <button class="btn" onclick={onclose}>Close</button>
    </div>
  </div>
</div>

<style>
  .back{display:grid;place-items:center}
  .box{width:min(580px,calc(100vw - 48px));max-height:calc(100vh - 64px);overflow:auto;padding:20px 24px;display:flex;flex-direction:column;gap:12px}
  .top{display:flex;gap:16px;align-items:center}
  h2{margin:0 0 4px;font-size:16px;font-weight:500;line-height:24px}
  .card{padding:12px;border:1px solid var(--line);border-radius:8px;background:var(--bg-raised);display:flex;flex-direction:column;gap:4px}
  .pre{white-space:pre-wrap;overflow-wrap:anywhere}
  details summary{cursor:pointer;color:var(--text-2)}
  .log{max-height:160px;overflow:auto;font-family:var(--font-mono);font-size:12px;white-space:pre-wrap;overflow-wrap:anywhere;margin:8px 0 0;padding:8px;background:var(--bg-base);border-radius:6px}
  .row{display:flex;gap:8px;flex-wrap:wrap}
</style>
