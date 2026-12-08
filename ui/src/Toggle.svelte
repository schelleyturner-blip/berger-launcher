<script>
  let { on = false, onchange, label = '' } = $props()
</script>

<button class="t" class:on role="switch" aria-checked={on} aria-label={label} onclick={() => onchange(!on)}><span></span></button>

<style>
  .t{width:40px;height:22px;padding:2px;display:flex;align-items:center;justify-content:flex-start;border:1px solid var(--line-strong);border-radius:var(--r-ctl);background:var(--bg-input);transition:background-color var(--t-hover) var(--ease)}
  .t span{display:block;width:16px;height:16px;border-radius:2px;background:var(--text-3);transition:transform var(--t-hover) var(--ease)}
  .t.on{background:var(--btn-primary-bg);border-color:var(--btn-primary-bg)}
  .t.on span{background:var(--btn-primary-fg);transform:translateX(18px)}
</style>
