<script>
  // A small button that puts a setting back to Berger's own default. It only shows when the setting has been changed.
  let { label, keys, cfg, defaults, onreset } = $props()
  const differs = $derived(!!defaults && keys.some((k) => (cfg[k] ?? null) !== (defaults[k] ?? null)))
  const patch = () => Object.fromEntries(keys.map((k) => [k, defaults[k] ?? null]))
</script>

{#if differs}
  <button class="reset" aria-label="Reset {label} to its default" title="Reset to default" onclick={() => onreset(patch())}>Reset</button>
{/if}

<style>
  .reset{margin-left:10px;background:none;border:0;padding:0;font-size:12px;font-weight:400;color:var(--text-2);text-decoration:underline;cursor:pointer}
  .reset:hover{color:var(--text)}
</style>
