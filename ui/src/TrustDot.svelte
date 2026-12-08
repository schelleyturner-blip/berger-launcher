<script>
  import { trustMeta, trustText } from './lib.js'
  let { entry, onclick } = $props()
  const m = $derived(trustMeta[entry.trust])
</script>

<button class="dotbtn" onclick={onclick} aria-label="{m.label}: {entry.name}. Open details">
  <i class="dot" style="background:{m.color}"></i>
  <span class="tip" role="tooltip"><b>{m.label}</b>{trustText(entry, true)}</span>
</button>

<style>
  .dotbtn{position:relative;display:inline-flex;align-items:center;justify-content:center;width:20px;height:20px;padding:0;border:0;background:transparent;border-radius:var(--r-ctl);flex-shrink:0}
  .dot{display:block;width:8px;height:8px;border-radius:50%}
  .tip{position:absolute;left:-4px;top:calc(100% + 6px);z-index:30;width:max-content;max-width:280px;padding:8px 10px;text-align:left;background:var(--bg-overlay);border:1px solid var(--line-strong);border-radius:var(--r-ctl);font-size:12px;line-height:1.45;color:var(--text-2);white-space:normal;opacity:0;visibility:hidden;pointer-events:none;transition:opacity var(--t-hover) var(--ease)}
  .tip b{display:block;font-weight:500;color:var(--text-1);margin-bottom:2px}
  .dotbtn:hover .tip,.dotbtn:focus-visible .tip{opacity:1;visibility:visible}
</style>
