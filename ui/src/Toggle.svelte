<script>
  let { on = false, onchange, label = '' } = $props()
</script>

<button class="t" class:on role="switch" aria-checked={on} aria-label={label} onclick={() => onchange(!on)}><span></span></button>

<style>
  .t{width:44px;height:24px;padding:3px;display:flex;align-items:center;justify-content:flex-start;border:1px solid var(--line2);border-radius:6px;background:#18181a}
  .t span{display:block;width:16px;height:16px;border-radius:3px;background:var(--mute)}
  .t.on{background:var(--accent);justify-content:flex-end}
  .t.on span{background:var(--bg)}
</style>
