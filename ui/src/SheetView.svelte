<script>
  import Pictures from './Pictures.svelte';
  let { stock, labels, art, start, page, outlines, shift, onstart } = $props();
  const per = $derived(stock.cols * stock.rows);
  const at = (i) => [(stock.left + (i % stock.cols) * stock.dx) * 72, (stock.top + Math.floor(i / stock.cols) * stock.dy) * 72];
</script>

<div class="stage sheet">
  <svg viewBox="0 0 612 792" role="group" aria-label="Full sheet. Choose the first label to print on.">
    <defs><g id="label-art"><Pictures views={art} /></g></defs>
    <rect class="paper" width="612" height="792" />
    {#each { length: per } as _, i}
      {@const [x, y] = at(i)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <g transform="translate({x} {y})" class={["slot", { used: page === 0 && i < start }]} onclick={() => page === 0 && onstart(i)} role="button" tabindex="-1" aria-label="Start at label {i + 1}">
        <rect width={stock.w * 72} height={stock.h * 72} rx={stock.radius * 72} class={{ outlines }} />
        {#if labels[i] != null}<g transform="translate({shift.x * 72} {shift.y * 72})">{#if art.length}<use href="#label-art" />{/if}<path d={labels[i]} /></g>{/if}
        <title>Start printing here (label {i + 1})</title>
      </g>
    {/each}
  </svg>
</div>
