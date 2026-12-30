<script>
  import Pictures from './Pictures.svelte';
  import { nameOf } from './fields.js';
  let { stock, elements, views, selected, flagged, zoom, onselect, onbegin, onchange, onword, onfile, editing = $bindable(null), svg = $bindable() } = $props();

  let boxW = $state(700), boxH = $state(400);
  let guides = $state([]);
  const RULE = 26, PAD = 22;
  // Pixels per inch on screen.
  const scale = $derived(Math.max(40, Math.min((boxW - RULE - 2 * PAD) / stock.w, (boxH - RULE - 2 * PAD) / stock.h)) * zoom);
  const W = $derived(stock.w * scale), H = $derived(stock.h * scale);
  const sel = $derived(elements.find((e) => e.id === selected));
  // As printed, images lie behind everything else. The selected field is on top here, so it can always be dragged.
  const stack = $derived(elements.toSorted((a, b) => (b.field === 'image') - (a.field === 'image')));
  const layers = $derived(stack.toSorted((a, b) => (a.id === selected) - (b.id === selected)));
  /** The next field down at this point, going round to the top one again. */
  function below(e, m) {
    const r = svg.querySelector('[data-label]').getBoundingClientRect(), x = (m.clientX - r.left) / scale, y = (m.clientY - r.top) / scale;
    const here = stack.filter((o) => x >= o.x && x <= o.x + o.w && y >= o.y && y <= o.y + o.h).reverse();
    return here[(here.findIndex((o) => o.id === e.id) + 1) % here.length] ?? e;
  }
  const typing = $derived(elements.find((e) => e.id === editing && e.field === 'text'));
  const start = (node) => { node.focus({ preventScroll: true }); node.select(); };
  const ticks = (len) => Array.from({ length: Math.floor(len * 8 + 0.001) + 1 }, (_, i) => i);
  const HANDLES = [[0, 0], [0.5, 0], [1, 0], [1, 0.5], [1, 1], [0.5, 1], [0, 1], [0, 0.5]];
  const CURSOR = ['nwse', 'ns', 'nesw', 'ew', 'nwse', 'ns', 'nesw', 'ew'];
  const r3 = (n) => Math.round(n * 1000) / 1000;

  /** Lines worth snapping to on one axis: edges, centre, and other fields. */
  function targets(axis, id) {
    const size = axis === 'x' ? stock.w : stock.h, len = axis === 'x' ? 'w' : 'h';
    const t = [0, 0.0625, size / 2, size - 0.0625, size];
    for (const e of elements) if (e.id !== id) t.push(e[axis], e[axis] + e[len] / 2, e[axis] + e[len]);
    return t;
  }
  /** Shifts so that the nearest of `points` meets a target. */
  function snap(axis, points, id) {
    let best = null;
    for (const t of targets(axis, id)) for (const p of points) {
      const d = t - p;
      if (Math.abs(d) * scale < 7 && (!best || Math.abs(d) < Math.abs(best.d))) best = { d, t };
    }
    if (best) guides.push({ axis, at: best.t });
    return best?.d ?? 0;
  }

  function drop(ev) {
    const file = ev.dataTransfer.files[0];
    if (!file) return;
    ev.preventDefault();
    const r = svg.querySelector('[data-label]').getBoundingClientRect();
    onfile(file, { x: (ev.clientX - r.left) / scale, y: (ev.clientY - r.top) / scale });
  }

  function drag(ev, e, handle) {
    if (ev.button) return;
    ev.preventDefault();
    ev.stopPropagation();
    const again = !handle && e.id === selected && e.field !== 'text';
    onselect(e.id);
    svg.focus({ preventScroll: true });
    const from = { ...e }, x0 = ev.clientX, y0 = ev.clientY;
    let moved = false;
    const move = (m) => {
      if (m.pointerId !== ev.pointerId) return;
      const px = m.clientX - x0, py = m.clientY - y0;
      if (!moved && Math.hypot(px, py) < 3) return;
      if (!moved) { moved = true; onbegin(); }
      const dx = px / scale, dy = py / scale, free = m.altKey;
      guides = [];
      const next = {};
      if (!handle) {
        next.x = from.x + dx;
        next.y = from.y + dy;
        if (!free) {
          next.x += snap('x', [next.x, next.x + from.w / 2, next.x + from.w], e.id);
          next.y += snap('y', [next.y, next.y + from.h / 2, next.y + from.h], e.id);
        }
      } else {
        for (const [axis, len, side, d] of [['x', 'w', handle[0], dx], ['y', 'h', handle[1], dy]]) {
          if (side === 0.5) continue;
          let edge = from[axis] + side * from[len] + d;
          if (!free) edge += snap(axis, [edge], e.id);
          const other = from[axis] + (1 - side) * from[len];
          const size = Math.max(0.06, side ? edge - other : other - edge);
          next[len] = size;
          next[axis] = side ? other : other - size;
        }
        if (e.field === 'image') {
          // Keep the picture's shape: the side that grew more leads, and the far corner stays put.
          const k = Math.max(next.w / from.w, next.h / from.h);
          for (const [axis, len, side] of [['x', 'w', handle[0]], ['y', 'h', handle[1]]]) {
            next[len] = from[len] * k;
            next[axis] = side ? from[axis] : from[axis] + from[len] - next[len];
          }
        }
      }
      for (const k in next) next[k] = r3(next[k]);
      onchange(e.id, next);
    };
    const end = (m) => {
      if (m.pointerId !== ev.pointerId) return;
      guides = [];
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', end);
      removeEventListener('pointercancel', end);
      // A plain click on the selected field reaches what is under or over it.
      if (again && !moved && m.type === 'pointerup') onselect(below(e, m).id);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', end);
    addEventListener('pointercancel', end);
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="stage" ondragover={(ev) => { if (ev.dataTransfer.types.includes('Files')) ev.preventDefault(); }} ondrop={drop} bind:clientWidth={boxW} bind:clientHeight={boxH}>
  <div class="desk">
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <svg bind:this={svg} width={W + RULE + 2 * PAD} height={H + RULE + 2 * PAD} tabindex="0" role="application"
    aria-label="Label design. Select a field, then use the arrow keys to move it." onpointerdown={() => onselect(null)}>
    <g class="ruler" transform="translate({RULE + PAD} {RULE - 6})">
      {#each ticks(stock.w) as i}
        <line x1={(i / 8) * scale} x2={(i / 8) * scale} y2={i % 8 ? (i % 4 ? -4 : -8) : -13} />
        {#if i % 4 === 0 && (i % 8 === 0 || scale > 110)}<text x={(i / 8) * scale + 3} y="-8">{i / 8}{i ? '' : ' in'}</text>{/if}
      {/each}
    </g>
    <g class="ruler" transform="translate({RULE - 6} {RULE + PAD})">
      {#each ticks(stock.h) as i}
        <line y1={(i / 8) * scale} y2={(i / 8) * scale} x2={i % 8 ? (i % 4 ? -4 : -8) : -13} />
        {#if i && i % 4 === 0}<text x="-19" y={(i / 8) * scale - 3}>{i / 8}</text>{/if}
      {/each}
    </g>
    <g transform="translate({RULE + PAD} {RULE + PAD})">
      <rect class="paper" data-label width={W} height={H} rx={stock.radius * scale} />
      <rect class="safe" x={0.0625 * scale} y={0.0625 * scale} width={W - 0.125 * scale} height={H - 0.125 * scale} />
      <g transform="scale({scale / 72})" class="print">
        <Pictures {views} />
        {#each views.filter((v) => !v.m) as v (v.id)}<path d={v.d} />{/each}
      </g>
      {#each layers as e (e.id)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <rect class={["hit", { on: e.id === selected, bad: flagged.has(e.id) }]} data-field={e.field} x={e.x * scale} y={e.y * scale} width={e.w * scale} height={e.h * scale}
          onpointerdown={(ev) => drag(ev, e)} ondblclick={() => { if (e.field === 'text') editing = e.id; }}><title>{nameOf(e)}</title></rect>
      {/each}
      {#each guides as g}
        {#if g.axis === 'x'}<line class="guide" x1={g.at * scale} x2={g.at * scale} y1="-12" y2={H + 12} />
        {:else}<line class="guide" y1={g.at * scale} y2={g.at * scale} x1="-12" x2={W + 12} />{/if}
      {/each}
      {#if sel}
        {#each HANDLES as h, i}
          {#if h.every((v) => v !== 0.5) || sel.field !== 'image' && (h[0] === 0.5 ? sel.w : sel.h) * scale > 46}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <g class="handle" style="cursor:{CURSOR[i]}-resize" transform="translate({(sel.x + h[0] * sel.w) * scale} {(sel.y + h[1] * sel.h) * scale})" onpointerdown={(ev) => drag(ev, sel, h)}>
              <circle r="11" class="grab" /><circle r="5.5" />
            </g>
          {/if}
        {/each}
      {/if}
    </g>
  </svg>
  {#if typing}
    {#key typing.id}
      <textarea id="type-here" class="typing" aria-label="Custom text" {@attach start} value={typing.text}
        style="left:{RULE + PAD + typing.x * scale}px;top:{RULE + PAD + typing.y * scale}px;width:{Math.max(90, typing.w * scale)}px;height:{Math.max(30, typing.h * scale)}px;font-size:{Math.max(12, (typing.size / 72) * scale)}px;font-weight:{typing.bold ? 700 : 400};text-align:{typing.align}"
        oninput={(ev) => onword(typing.id, ev.target.value)} onblur={() => (editing = null)}
        onkeydown={(ev) => { if (ev.key === 'Escape') { ev.stopPropagation(); editing = null; svg.focus({ preventScroll: true }); } }}></textarea>
    {/key}
  {/if}
  </div>
</div>
