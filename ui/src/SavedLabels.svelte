<script>
  import Pictures from './Pictures.svelte';
  import { renderLabel } from './engine.js';
  let { labels, item, stockOf, onpick } = $props();
  const cards = $derived(labels.filter((d) => stockOf(d.design?.stock) && Array.isArray(d.design.elements)).map((d) => {
    const s = stockOf(d.design.stock);
    let path = '', views = [];
    try { views = renderLabel(d.design, item); path = views.map((v) => v.d).join(''); } catch { /* shown blank */ }
    return { d, s, path, views };
  }));
</script>

<ul class="cards">
  {#each cards as c (c.d.id)}
    <li><button onclick={() => onpick(c.d)}>
      <svg viewBox="0 0 {c.s.w * 72} {c.s.h * 72}" aria-hidden="true"><rect width={c.s.w * 72} height={c.s.h * 72} rx={c.s.radius * 72} /><Pictures views={c.views} /><path d={c.path} /></svg>
      <b>{c.d.name}</b><span>Avery {c.d.design.part ?? c.s.id}</span>
    </button></li>
  {/each}
</ul>
