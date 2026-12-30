<script>
  import Logo from './Logo.svelte';
  import * as engine from './engine.js';
  import { BOOKS, FIELDS, PRESETS, PROBLEMS, make, nameOf, newId, rescale } from './fields.js';
  import { ACCEPT, isPicture, readPicture } from './pictures.js';
  import { clean } from './clean.js';
  import { api, canLabels, demo } from './api.js';
  import ItemsStep from './ItemsStep.svelte';
  import LabelCanvas from './LabelCanvas.svelte';
  import SheetView from './SheetView.svelte';

  const KEY = 'labelplus-1';
  const STOCKS = engine.stocks();
  const stockOf = (id) => STOCKS.find((s) => s.id === id);
  const saved = (() => { try { return JSON.parse(localStorage.getItem(KEY)) ?? {}; } catch { return {}; } })();
  const ok = stockOf(saved.design?.stock) && Array.isArray(saved.design.elements);

  let design = $state.raw(ok ? saved.design : { stock: '5160', elements: PRESETS[0].build(stockOf('5160')) });
  let part = $state(ok && stockOf(saved.design.stock).parts.includes(saved.part) ? saved.part : design.stock);
  let print = $state({ outlines: false, start: 0, printer: 0, printers: [{ name: 'My printer', x: 0, y: 0 }], ...saved.print });
  if (!Array.isArray(print.printers) || !print.printers.length) print.printers = [{ name: 'My printer', x: +print.x || 0, y: +print.y || 0 }];
  if (!print.printers[print.printer]) print.printer = 0;
  // The work list lasts as long as the tab does.
  const LIST = 'labelplus-list';
  let list = $state.raw((() => { try { return JSON.parse(sessionStorage.getItem(LIST)) ?? []; } catch { return []; } })());
  let tidy = $state(saved.tidy ?? true);
  let sheet = $state(0);
  let designs = $state.raw([]);
  let current = $state(saved.current ?? null);
  let editing = $state(null);
  let naming = $state(null);
  let selected = $state(null);
  let book = $state(0);
  let view = $state('items');
  let zoom = $state(1);
  let past = $state.raw([]), future = $state.raw([]);
  let svg = $state();
  let ghost = $state(null);
  let note = $state('');

  const stock = $derived(stockOf(design.stock));
  const per = $derived(stock.cols * stock.rows);
  const sel = $derived(design.elements.find((e) => e.id === selected));
  const printer = $derived(print.printers[print.printer]);
  // Until there are items, the designer shows sample books.
  const cleaned = $derived(list.map((r) => clean(r.item)));
  const dirty = $derived(cleaned.filter((item, i) => item !== list[i].item).length);
  const items = $derived(!list.length ? BOOKS : tidy ? cleaned : list.map((r) => r.item));
  const at = $derived(Math.min(book, items.length - 1));
  const views = $derived(engine.renderLabel(design, items[at]));
  // Checking every item takes a moment on long lists, so it waits for a pause.
  let raw = $state.raw([]);
  $effect(() => {
    const d = design, all = items;
    const t = setTimeout(() => (raw = engine.check(d, all)), all.length > 50 ? 200 : 0);
    return () => clearTimeout(t);
  });
  const findings = $derived(raw
    .map((f) => ({ ...f, kind: PROBLEMS[f.problem][0], say: f.chars ? (f.count > 1 ? `has characters the label font cannot print, first ${f.chars}` : `has ${f.chars}, which the label font cannot print`) : PROBLEMS[f.problem][1], el: design.elements.find((e) => e.id === f.id) }))
    .filter((f) => f.el)
    .sort((a, b) => 'bwi'.indexOf(a.kind[0]) - 'bwi'.indexOf(b.kind[0])));
  const flagged = $derived(new Set(findings.filter((f) => f.kind === 'bad').map((f) => f.id)));
  const start = $derived(Math.min(Math.max(0, print.start), per - 1));
  const jobs = $derived(list.length ? list.flatMap((r, i) => Array(r.copies).fill(items[i])) : BOOKS);
  const sheets = $derived(Math.ceil((start + jobs.length) / per));
  const page = $derived(Math.min(sheet, sheets - 1));
  const art = $derived(views.filter((v) => v.m));
  const labels = $derived.by(() => {
    if (view !== 'sheet') return [];
    const seen = new Map();
    return Array.from({ length: per }, (_, slot) => {
      const item = jobs[page * per + slot - start];
      if (!item) return null;
      if (!seen.has(item)) seen.set(item, engine.renderLabel(design, item).map((v) => v.d).join(''));
      return seen.get(item);
    });
  });

  // Pictures make this large, so it waits for a pause in the dragging.
  let keep = () => {};
  $effect(() => {
    const now = { design, part, print: $state.snapshot(print), current, tidy };
    keep = () => { keep = () => {}; try { localStorage.setItem(KEY, JSON.stringify(now)); } catch { /* full or private */ } };
    const t = setTimeout(() => keep(), 250);
    return () => clearTimeout(t);
  });

  $effect(() => {
    const data = JSON.stringify(list);
    try { sessionStorage.setItem(LIST, data); } catch { /* full or private */ }
  });

  function addItems(found) {
    const have = new Set(list.map((r) => r.key)), fresh = [];
    for (const item of found) {
      const key = item.itemnumber ? `i${item.itemnumber}` : `b${item.barcode}`;
      if (!have.has(key)) { have.add(key); fresh.push({ key, item, copies: 1 }); }
    }
    list = [...list, ...fresh];
    return { added: fresh.length, repeats: found.length - fresh.length };
  }

  if (canLabels) api.designs().then((d) => (designs = d), (e) => (note = e.message));
  // Koha returns the keys in its own order, so sort them before comparing.
  const plain = (d) => JSON.stringify([d.stock, d.elements.map((e) => Object.entries(e).sort(([a], [b]) => (a < b ? -1 : 1)))]);
  const same = (d) => plain(d) === plain(design);
  const open = $derived(designs.find((d) => d.id === current));
  function openDesign(d) {
    if (!stockOf(d.design?.stock) || !Array.isArray(d.design.elements)) { note = 'This label uses a sheet size that this version does not know.'; return; }
    begin();
    if (d.design.stock !== stock.id) print.start = 0;
    design = { stock: d.design.stock, elements: d.design.elements.filter((e) => e.field !== 'image' || isPicture(e.image)) };
    part = stockOf(design.stock).parts.includes(d.design.part) ? d.design.part : design.stock;
    current = d.id; selected = null; naming = null;
  }
  async function keepDesign(id, name) {
    name = name.trim();
    if (!name) return;
    if (designs.some((d) => d.id !== id && d.name.toLowerCase() === name.toLowerCase())) { note = `There is already a saved label called “${name}”. Choose another name.`; return; }
    try {
      const d = await api.saveDesign(id, name, { ...design, part });
      designs = [...designs.filter((x) => x.id !== d.id), d].sort((a, b) => a.name.localeCompare(b.name));
      current = d.id; naming = null; note = `Saved “${d.name}”. It will be under Items whenever you have a list to print.`;
    } catch (e) { note = `The label was not saved. ${e.message}`; }
  }
  let doomed = $state(null);
  async function dropDesign(id) {
    try {
      await api.deleteDesign(id);
      designs = designs.filter((d) => d.id !== id);
      if (current === id) current = null;
      doomed = null;
    } catch (e) { note = `The label was not deleted. ${e.message}`; }
  }
  function pickPrinter(v) {
    if (v !== 'new') { print.printer = +v; return; }
    print.printers.push({ name: `Printer ${print.printers.length + 1}`, x: 0, y: 0 });
    print.printer = print.printers.length - 1;
  }

  // Undo. Edits with the same key close together count as one step.
  let lastKey = '', lastAt = 0;
  const snap = () => ({ design, part, current });
  function begin(key = '') {
    const now = Date.now();
    if (!key || key !== lastKey || now - lastAt > 900) { past = [...past.slice(-99), snap()]; future = []; }
    lastKey = key; lastAt = now;
  }
  function restore(s) {
    ({ design, part, current } = s);
    editing = null;
    lastKey = '';
    if (!design.elements.some((e) => e.id === selected)) selected = null;
  }
  function undo() { if (past.length) { future = [snap(), ...future]; const s = past.at(-1); past = past.slice(0, -1); restore(s); } }
  function redo() { if (future.length) { past = [...past, snap()]; const s = future[0]; future = future.slice(1); restore(s); } }

  const patch = (id, p) => { design = { ...design, elements: design.elements.map((e) => (e.id === id ? { ...e, ...p } : e)) }; };
  const set = (p, key = '') => { if (sel) { begin(key && `${sel.id}${key}`); patch(sel.id, p); } };
  const setNumber = (k, v, lo, hi) => {
    v = parseFloat(v);
    if (!Number.isFinite(v)) return;
    v = Math.min(hi, Math.max(lo, v));
    const r3 = (n) => Math.round(n * 1000) / 1000;
    const both = sel.field === 'image' && { w: { h: r3((v * sel.h) / sel.w) }, h: { w: r3((v * sel.w) / sel.h) } }[k];
    set({ [k]: v, ...both }, k);
  };

  function add(field, at, over) {
    begin();
    let e = make(field, stock, over);
    if (at) {
      const keep = (v, len, max) => Math.round(Math.max(0, Math.min(max - len, v - len / 2)) * 1000) / 1000;
      e = { ...e, x: keep(at.x, e.w, stock.w), y: keep(at.y, e.h, stock.h) };
    }
    design = { ...design, elements: [...design.elements, e] };
    selected = e.id;
    editing = field === 'text' ? e.id : null;
  }
  let chooser = $state(), swapping = false;
  const choose = (swap) => { swapping = swap; chooser.click(); };
  async function picture(file, at, id) {
    if (!file) return;
    note = '';
    try {
      const got = await readPicture(file);
      const old = design.elements.find((e) => e.id === id);
      if (!old) { add('image', at, got); return; }
      // The new picture takes the old one's place, inside the same box.
      const side = old.rotate % 180 !== 0, [pw, ph] = side ? [got.ih, got.iw] : [got.iw, got.ih];
      const k = Math.min(old.w / pw, old.h / ph), r3 = (n) => Math.round(n * 1000) / 1000;
      begin();
      patch(id, { ...got, w: r3(pw * k), h: r3(ph * k), x: r3(old.x + (old.w - pw * k) / 2), y: r3(old.y + (old.h - ph * k) / 2) });
    } catch (e) { note = `The image was not added. ${e.message}`; }
  }
  /** Custom text grows its box downwards as lines are added. */
  function word(id, text) {
    const e = design.elements.find((x) => x.id === id);
    if (!e) return;
    begin(`${id}text`);
    const need = Math.min(stock.h - e.y, (text.split('\n').length * e.size * 1.15) / 72);
    patch(id, { text, h: e.rotate ? e.h : Math.round(Math.max(e.h, need) * 1000) / 1000 });
  }
  function remove() { if (sel) { begin(); design = { ...design, elements: design.elements.filter((e) => e.id !== sel.id) }; selected = null; } }
  function duplicate() {
    if (!sel) return;
    begin();
    const e = { ...sel, id: newId(), x: sel.x + 0.08, y: sel.y + 0.08 };
    design = { ...design, elements: [...design.elements, e] };
    selected = e.id;
  }
  function turn() {
    const cx = sel.x + sel.w / 2, cy = sel.y + sel.h / 2, r3 = (n) => Math.round(n * 1000) / 1000;
    const rotate = { 0: 270, 270: 90, 90: 0 }[sel.rotate], swap = (sel.rotate === 0) !== (rotate === 0);
    const [w, h] = swap ? [sel.h, sel.w] : [sel.w, sel.h];
    set({ rotate, w, h, x: r3(cx - w / 2), y: r3(cy - h / 2) });
  }
  function pickStock(p) {
    const next = STOCKS.find((s) => s.parts.includes(p));
    begin();
    if (next.id !== stock.id) { design = { stock: next.id, elements: rescale(design.elements, stock, next) }; print.start = 0; }
    part = p;
  }
  function usePreset(p) { begin(); current = null; editing = null; design = { ...design, elements: p.build(stock) }; selected = null; view = 'label'; }

  function keys(ev) {
    if (ev.target.closest?.('input,select,textarea')) return;
    const cmd = ev.metaKey || ev.ctrlKey, k = ev.key.toLowerCase();
    if (cmd && k === 'z') { ev.preventDefault(); ev.shiftKey ? redo() : undo(); return; }
    if (cmd && k === 'y') { ev.preventDefault(); redo(); return; }
    if (!sel || view !== 'label') return;
    if (cmd && k === 'd') { ev.preventDefault(); duplicate(); return; }
    if (cmd) return;
    const step = ev.shiftKey ? 0.05 : 0.01;
    const by = { arrowleft: [-step, 0], arrowright: [step, 0], arrowup: [0, -step], arrowdown: [0, step] }[k];
    if (by) { ev.preventDefault(); nudge(...by); }
    else if (k === 'delete' || k === 'backspace') { ev.preventDefault(); remove(); }
    else if (k === 'escape') selected = null;
  }
  const nudge = (dx, dy) => set({ x: Math.round((sel.x + dx) * 1000) / 1000, y: Math.round((sel.y + dy) * 1000) / 1000 }, 'nudge');

  /** Drag a field out of the list. Pointer events also cover touch and pencil. */
  function pull(ev, f) {
    if (ev.button) return;
    const x0 = ev.clientX, y0 = ev.clientY;
    const move = (m) => {
      if (ghost || Math.hypot(m.clientX - x0, m.clientY - y0) > 5) ghost = { name: f.name, x: m.clientX, y: m.clientY };
    };
    const done = (m) => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', done);
      removeEventListener('pointercancel', done);
      const dragged = ghost;
      ghost = null;
      const r = svg?.querySelector('[data-label]')?.getBoundingClientRect();
      if (!dragged || !r || m.type === 'pointercancel') return;
      // The click that follows a drag must not add a second field.
      swallow = true;
      setTimeout(() => (swallow = false), 0);
      const x = m.clientX - r.left, y = m.clientY - r.top;
      if (x > -20 && y > -20 && x < r.width + 20 && y < r.height + 20) add(f.field, { x: (x / r.width) * stock.w, y: (y / r.height) * stock.h });
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', done);
    addEventListener('pointercancel', done);
  }
  let swallow = false;
  let more = $state(false);

  const makePdf = () => engine.renderPdf(design, jobs, { start, shift_x: +printer.x || 0, shift_y: +printer.y || 0, outlines: print.outlines });
  function openPdf() {
    try {
      const url = URL.createObjectURL(new Blob([makePdf()], { type: 'application/pdf' }));
      note = window.open(url) ? 'The PDF is open in a new tab. Print it at 100% or “Actual size”, never “Fit to page”.' : 'Your browser blocked the new tab. Use Save PDF instead.';
      setTimeout(() => URL.revokeObjectURL(url), 600000);
    } catch (e) { note = `The PDF could not be made. ${e?.message ?? ''}`; }
  }
  async function save() {
    note = '';
    try {
      const bytes = makePdf();
      const filename = `labels-${part}.pdf`, data = new Blob([bytes], { type: 'application/pdf' });
      if (window.claude?.use) {
        const downloads = await window.claude.use('downloads');
        if (!downloads) { note = 'This view cannot save files. Open the page on claude.ai to save the PDF.'; return; }
        await downloads.save({ filename, data });
      } else {
        const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(data), download: filename });
        a.click();
        setTimeout(() => URL.revokeObjectURL(a.href), 10000);
      }
      note = 'Print it at 100% or “Actual size”, never “Fit to page”.';
    } catch (e) {
      note = `The PDF was not saved. ${e?.message ?? ''}`;
    }
  }
</script>

<svelte:window onkeydown={keys} onpagehide={() => keep()} />
<input id="image-file" type="file" accept={ACCEPT} hidden bind:this={chooser} onchange={(ev) => { const f = ev.target.files[0]; ev.target.value = ''; picture(f, null, swapping ? selected : null); }} />

{#snippet num(label, k, lo, hi, step)}
  <label>{label}<input id="f-{k}" type="number" {step} value={sel[k]} onchange={(ev) => setNumber(k, ev.target.value, lo, hi)} /></label>
{/snippet}
{#snippet choice(label, k, options)}
  <fieldset><legend>{label}</legend>
    <div class="seg">{#each options as [v, name]}<button aria-pressed={sel[k] === v} onclick={() => set({ [k]: v })}>{name}</button>{/each}</div>
  </fieldset>
{/snippet}

<header>
  <h1>{#if !demo}<a href="/cgi-bin/koha/tools/tools-home.pl">Koha</a> {/if}<Logo /></h1>
  <nav class="seg view" aria-label="Steps">
    <button aria-current={view === 'items' ? 'step' : undefined} onclick={() => (view = 'items')}>Items{list.length ? ` (${list.length.toLocaleString()})` : ''}</button>
    <button aria-current={view === 'label' ? 'step' : undefined} onclick={() => (view = 'label')}>Design</button>
    <button aria-current={view === 'sheet' ? 'step' : undefined} onclick={() => (view = 'sheet')}>Print</button>
  </nav>
  <label class="stock">Avery sheet
    <select id="stock" value={part} onchange={(ev) => pickStock(ev.target.value)}>
      {#each STOCKS as s}
        <optgroup label="{s.name}, {s.cols * s.rows} per sheet">
          {#each s.parts as p}<option value={p}>{p}</option>{/each}
        </optgroup>
      {/each}
    </select>
  </label>
  <p class="dims">{+stock.w.toFixed(3)} × {+stock.h.toFixed(3)} in, {per} per sheet</p>
  {#if view === 'label'}
    <div class="row">
      <button onclick={undo} disabled={!past.length}>Undo</button>
      <button onclick={redo} disabled={!future.length}>Redo</button>
      <button class="main" onclick={() => (view = 'sheet')}>Preview the sheet</button>
    </div>
  {/if}
</header>
{#if canLabels && view !== 'items'}
  <div class="savebar">
    {#if naming !== null}
      <form onsubmit={(ev) => { ev.preventDefault(); keepDesign(null, naming); }}>
        <label for="design-name">Name this label</label>
        <!-- svelte-ignore a11y_autofocus -->
        <input id="design-name" type="text" maxlength="120" required autofocus bind:value={naming} />
        <button class="main">Save</button><button type="button" onclick={() => (naming = null)}>Cancel</button>
      </form>
    {:else}
      <p>{#if open}<b>{open.name}</b>{same(open.design) ? '' : ', with unsaved changes'}{:else}This label is not saved yet{/if}</p>
      {#if open && !same(open.design)}<button class="main" onclick={() => keepDesign(open.id, open.name)}>Save changes</button>{/if}
      <button class={{ main: !open }} onclick={() => (naming = '')}>{open ? 'Save as a new label' : 'Save this label'}</button>
    {/if}
  </div>
{/if}
<p class="note" role="status">{note}</p>

{#if !canLabels}
  <p class="refuse">Your Koha account cannot make labels. Ask an administrator for the “Create printable labels and barcodes” permission under Tools.</p>
{:else if view === 'items'}
  <ItemsStep {list} onadd={addItems} onchange={(l) => (list = l)} onnext={() => (view = 'label')} labels={designs} first={items[0]} {stockOf} onlabel={(d) => { openDesign(d); if (current === d.id) view = 'sheet'; }} sheets="{sheets} {sheets === 1 ? 'sheet' : 'sheets'} of {part}" />
{:else}
<main class={{ printing: view === 'sheet' }}>
  {#if view === 'label'}<section class="fields" aria-label="Fields">
    <h2>Drag onto the label</h2>
    <div class="chips">
      {#each FIELDS.filter((f) => !f.file && (!f.more || more)) as f}
        <button class="chip" onpointerdown={(ev) => pull(ev, f)} onclick={() => { if (!swallow) { view = 'label'; add(f.field); } }}>{f.name}</button>
      {/each}
      <button class="plain" onclick={() => (more = !more)}>{more ? 'Fewer fields' : 'More fields'}</button>
      <button id="add-image" onclick={() => choose(false)}>Add an image…</button>
    </div>
    <h2>Start from</h2>
    <div class="chips">
      {#each PRESETS as p}<button class="plain" onclick={() => usePreset(p)}>{p.name}</button>{/each}
    </div>
    <h2>Saved labels</h2>
    <div class="chips">
      {#each designs as d (d.id)}
        {#if doomed === d.id}
          <div class="ask">Delete “{d.name}” for everyone? <button onclick={() => dropDesign(d.id)}>Delete</button><button onclick={() => (doomed = null)}>Keep</button></div>
        {:else}
          <div class="saved"><button class="plain" aria-pressed={current === d.id} onclick={() => openDesign(d)}>{d.name}</button><button aria-label="Delete {d.name}" onclick={() => (doomed = d.id)}>×</button></div>
        {/if}
      {/each}
      {#if !designs.length}<p class="hint">Labels you save appear here and under Items.</p>{/if}
    </div>
  </section>{/if}

  <section class="work" aria-label="Preview">
    {#if view === 'label'}
      <LabelCanvas bind:svg bind:editing onword={word} onfile={(f, at) => picture(f, at)} {stock} elements={design.elements} {views} {selected} {flagged} {zoom}
        onselect={(id) => (selected = id)} onbegin={() => begin()} onchange={patch} />
    {:else}
      <SheetView {stock} {labels} {art} {start} outlines={print.outlines} {page} shift={{ x: +printer.x || 0, y: +printer.y || 0 }} onstart={(i) => (print.start = i)} />
    {/if}
    <div class="under">
      {#if view === 'sheet'}
        <div class="books">
          <button aria-label="Previous sheet" disabled={page === 0} onclick={() => (sheet = page - 1)}>‹</button>
          <p><b>Sheet {page + 1} of {sheets}</b><span>{jobs.length.toLocaleString()} {list.length ? 'labels' : 'sample labels'}</span></p>
          <button aria-label="Next sheet" disabled={page + 1 >= sheets} onclick={() => (sheet = page + 1)}>›</button>
        </div>
      {:else}
      <div class="books">
        <button aria-label="Previous item" onclick={() => (book = (at + items.length - 1) % items.length)}>‹</button>
        <p><b>{items[at].title || items[at].barcode}</b><span>{list.length ? 'Item' : 'Sample book'} {at + 1} of {items.length.toLocaleString()}</span></p>
        <button aria-label="Next item" onclick={() => (book = (at + 1) % items.length)}>›</button>
      </div>
        <label class="zoom">Zoom <input id="zoom" type="range" min="1" max="4" step="0.1" bind:value={zoom} /></label>
      {/if}
    </div>
  </section>

  <section class="side" aria-label="Settings">
    {#if view === 'sheet'}
      <h2>Print {jobs.length.toLocaleString()} {jobs.length === 1 ? 'label' : 'labels'}</h2>
      {#if !list.length}<p class="hint">These are sample books. Add your own under Items.</p>{/if}
      <div class="row wrap">
        {#if !demo}<button class="main" onclick={openPdf}>Open to print</button>{/if}
        <button class={{ main: demo }} onclick={save}>Save PDF</button>
      </div>
      <label class="gap">First label to use<input id="start" type="number" min="1" max={per} value={start + 1} onchange={(ev) => (print.start = Math.min(per, Math.max(1, Math.round(+ev.target.value) || 1)) - 1)} /></label>
      <p class="hint">Part-used sheet? Click the first unused label on the first sheet.</p>
      <h3>Printer alignment</h3>
      <label>Printer
        <select id="printer" value={String(print.printer)} onchange={(ev) => pickPrinter(ev.target.value)}>
          {#each print.printers as p, i}<option value={String(i)}>{p.name}</option>{/each}
          <option value="new">Add a printer…</option>
        </select>
      </label>
      <label class="gap">Name<input id="printer-name" type="text" bind:value={print.printers[print.printer].name} /></label>
      <div class="pair">
        <label>Shift right, in<input id="shift-x" type="number" step="0.01" min="-0.5" max="0.5" bind:value={print.printers[print.printer].x} /></label>
        <label>Shift down, in<input id="shift-y" type="number" step="0.01" min="-0.5" max="0.5" bind:value={print.printers[print.printer].y} /></label>
      </div>
      <p class="hint">Use a minus number for left or up. This browser remembers it for each printer.</p>
      <label class="tick"><input id="outlines" type="checkbox" bind:checked={print.outlines} /> Print label edges, for a test on plain paper</label>
    {:else if sel}
      <h2>{nameOf(sel)}</h2>
      {#if sel.field === 'text'}
        <label>Wording<textarea id="f-text" rows="2" value={sel.text} oninput={(ev) => word(sel.id, ev.target.value)}></textarea></label>
      {/if}
      {#if sel.field === 'barcode'}
        {@render choice('Barcode type', 'symbology', [['code39', 'Code 39'], ['code128', 'Code 128'], ['codabar', 'Codabar']])}
      {:else if sel.field === 'image'}
        <label>Opacity, {Math.round((sel.opacity ?? 1) * 100)}%<input id="f-opacity" type="range" min="5" max="100" step="5" value={Math.round((sel.opacity ?? 1) * 100)} oninput={(ev) => set({ opacity: ev.target.value / 100 }, 'opacity')} /></label>
        <p class="hint">Images sit behind the text and barcode. To pick a field that overlaps another, click the same spot again.</p>
        <button class="gap" onclick={() => choose(true)}>Replace the image…</button>
      {:else}
        <div class="pair">
          {@render num('Type size, pt', 'size', 4, 144, 0.5)}
          <label class="tick"><input id="f-bold" type="checkbox" checked={sel.bold} onchange={(ev) => set({ bold: ev.target.checked })} /> Bold</label>
        </div>
        {@render choice('Align', 'align', [['left', 'Left'], ['center', 'Center'], ['right', 'Right']])}
        {#if sel.field === 'callnumber'}
          {@render choice('Break lines', 'split', [['lc', 'By part'], ['spaces', 'At spaces'], ['none', 'As needed']])}
        {/if}
        {@render choice('If it is too long', 'overflow', [['shrink', 'Shrink it'], ['shorten', 'Shorten it']])}
      {/if}
      <h3>Position, in inches</h3>
      <div class="pair">
        {@render num('Left', 'x', -1, stock.w, 0.01)}
        {@render num('Top', 'y', -1, stock.h, 0.01)}
        {@render num('Width', 'w', 0.06, 9, 0.01)}
        {@render num('Height', 'h', 0.06, 11, 0.01)}
      </div>
      <div class="nudge" role="group" aria-label="Nudge by a hundredth of an inch">
        <button aria-label="Left" onclick={() => nudge(-0.01, 0)}>←</button>
        <button aria-label="Up" onclick={() => nudge(0, -0.01)}>↑</button>
        <button aria-label="Down" onclick={() => nudge(0, 0.01)}>↓</button>
        <button aria-label="Right" onclick={() => nudge(0.01, 0)}>→</button>
      </div>
      <div class="row wrap">
        <button onclick={() => set({ x: Math.round((stock.w - sel.w) * 500) / 1000 })}>Center across</button>
        <button onclick={() => set({ y: Math.round((stock.h - sel.h) * 500) / 1000 })}>Center down</button>
        <button onclick={turn}>Turn</button>
        <button onclick={duplicate}>Duplicate</button>
        <button onclick={remove}>Remove</button>
      </div>
    {:else}
      <h2>Fine-tuning</h2>
      <p class="hint">Click a field on the label to change it. Double-click custom text to retype it. Drag its dots to resize. You can also drop a PNG, JPG or SVG file on the label. Arrow keys nudge it by 0.01 in, or 0.05 in with Shift. Hold Alt or Option to drag without snapping.</p>
    {/if}

    <h3>Checked against {items.length === 1 ? 'the' : 'all'} {items.length.toLocaleString()} {list.length ? (items.length === 1 ? 'item' : 'items') : 'sample books'}</h3>
    <ul class="checks">
      {#each findings as f}
        <li class={f.kind}><button onclick={() => { view = 'label'; selected = f.id; book = f.first; }}>
          <b>{nameOf(f.el)}</b> {f.say}{f.count > 1 ? `, on ${f.count.toLocaleString()} items` : ''}.
        </button></li>
      {:else}
        <li class="good">{design.elements.length ? 'Everything fits.' : 'The label is blank. Drag a field onto it.'}</li>
      {/each}
    </ul>
    <label class="tick"><input id="tidy" type="checkbox" bind:checked={tidy} /> Remove non-printing characters from Koha fields</label>
    <p class="hint">{dirty ? `Found in ${dirty.toLocaleString()} of your ${list.length === 1 ? 'items' : `${list.length.toLocaleString()} items`}. ` : ''}Barcodes are never changed, and neither are your Koha records.</p>
  </section>
</main>
{/if}

{#if ghost}<div class="ghost" style="left:{ghost.x}px;top:{ghost.y}px">{ghost.name}</div>{/if}
