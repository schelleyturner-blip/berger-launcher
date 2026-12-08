<script>
  let { preset, args, onchange } = $props()
  const help = {
    default: "Java's own defaults. A fine starting point.",
    optimized: 'G1 garbage collector tuned for short pauses, from the AllTheMods client guide. Smoother on big modpacks.',
    custom: 'Your own flags, separated by spaces. Wrong flags can stop the game from starting.'
  }
</script>

<div class="jvm">
  <select class="in" value={preset} onchange={(e) => onchange({ preset: e.currentTarget.value, args })} aria-label="Java flags preset">
    <option value="default">Default</option>
    <option value="optimized">Optimized (G1GC)</option>
    <option value="custom">Custom</option>
  </select>
  <div class="muted help">{help[preset] ?? ''}</div>
  {#if preset === 'custom'}
    <textarea class="in" placeholder="-XX:+UseG1GC -XX:MaxGCPauseMillis=50" value={args} oninput={(e) => onchange({ preset, args: e.currentTarget.value })} aria-label="Custom Java flags"></textarea>
  {/if}
</div>

<style>
  .jvm{display:flex;flex-direction:column;gap:8px;width:360px}
  .help{font-size:12px}
</style>
