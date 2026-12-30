<script>
  import { api, canReports, demo } from './api.js';
  import { BOOKS } from './fields.js';
  import SavedLabels from './SavedLabels.svelte';
  let { list, onadd, onchange, onnext, sheets, labels, stockOf, onlabel } = $props();

  let tab = $state('scan');
  let entry = $state('');
  let busy = $state(0);
  let told = $state({ text: '', bad: false });
  let missing = $state([]);
  let box = $state();
  let reports = $state.raw(null), batches = $state.raw(null);
  let search = $state('');
  let report = $state.raw(null);
  let answers = $state({});
  let queue = Promise.resolve();

  const shown = $derived((reports ?? []).filter((r) => `${r.name} ${r.group} ${r.id}`.toLowerCase().includes(search.trim().toLowerCase())));
  const total = $derived(list.reduce((n, r) => n + r.copies, 0));
  const TABS = [['scan', 'Scan or paste'], ['report', 'Saved report'], ['batch', 'Koha label batch']];
  const plural = (n, w) => `${n.toLocaleString()} ${w}${n === 1 ? '' : 's'}`;

  /** Runs one request after another, so scans keep their order. */
  function work(job) {
    busy += 1;
    queue = queue.then(job).catch((e) => (told = { text: e.message, bad: true })).finally(() => (busy -= 1));
    return queue;
  }
  function take(found, from) {
    const { added, repeats } = onadd(found.items);
    const lost = (found.missing ?? []).filter((b) => !missing.includes(b));
    missing = [...missing, ...lost];
    const say = [added ? `Added ${plural(added, 'item')}${from ? ` from “${from}”` : ''}.` : 'Nothing new to add.'];
    if (repeats) say.push(`${plural(repeats, 'item')} ${repeats === 1 ? 'was' : 'were'} already in the list.`);
    if (lost.length) say.push(`${plural(lost.length, 'barcode')} not found in Koha.`);
    if (found.more) say.push('The report has more than 5,000 rows, so only the first 5,000 were used.');
    told = { text: say.join(' '), bad: !added && !repeats };
  }
  const split = (text) => {
    let parts = text.split(/[\r\n\t,;]+/).map((s) => s.trim()).filter(Boolean);
    if (parts.length === 1) parts = parts[0].split(/\s+/);
    return [...new Set(parts.map((p) => p.replace(/^"|"$/g, '')).filter(Boolean))];
  };
  function lookup(text) {
    const codes = split(text);
    if (codes.length) work(async () => take(await api.items(codes)));
  }
  function paste(ev) {
    const text = ev.clipboardData?.getData('text') ?? '';
    if (split(text).length < 2) return;
    ev.preventDefault();
    lookup(text);
  }
  function enter(ev) {
    ev.preventDefault();
    lookup(entry);
    entry = '';
    box?.focus();
  }
  async function read(ev) {
    const file = ev.target.files[0];
    ev.target.value = '';
    if (file) lookup(await file.text());
  }

  $effect(() => { if (tab === 'scan') box?.focus(); });

  function open(t) {
    tab = t;
    told = { text: '', bad: false };
    if (t === 'report' && canReports && !reports) work(async () => (reports = (await api.reports()).toSorted((a, b) => b.likely - a.likely || a.name.localeCompare(b.name))));
    if (t === 'batch' && !batches) work(async () => (batches = await api.batches()));
  }
  function pick(r) {
    told = { text: '', bad: false };
    work(async () => {
      const full = await api.report(r.id);
      answers = Object.fromEntries(full.params.map((p) => [p.name, p.type === 'many' ? [] : p.type === 'choice' ? (p.all ? '%' : p.options[0]?.value ?? '') : '']));
      report = full;
      if (!full.params.length) await run();
    });
  }
  async function run() {
    const params = Object.fromEntries(report.params.map((p) => [p.name, p.type === 'many' ? answers[p.name].join('\n') : answers[p.name]]));
    take(await api.run(report.id, params), report.name);
  }
  function numbersOnly() {
    onadd(missing.map((barcode) => ({ barcode })));
    told = { text: `Added ${plural(missing.length, 'label')} with the barcode only.`, bad: false };
    missing = [];
  }
</script>

<div class="items">
  <section class="source" aria-label="Add items">
    <div class="seg tabs">
      {#each TABS as [id, name]}<button aria-pressed={tab === id} onclick={() => open(id)}>{name}</button>{/each}
    </div>

    {#if tab === 'scan'}
      <form onsubmit={enter}>
        <label for="scan">Scan a barcode, or paste a whole list</label>
        <div class="row"><input id="scan" bind:this={box} bind:value={entry} onpaste={paste} autocomplete="off" spellcheck="false" /><button class="main">Add</button></div>
      </form>
      <p class="hint">A list can be in rows or separated by commas. Copying a column from a spreadsheet works.</p>
      <p class="hint"><label class="file">Or choose a text file of barcodes<input id="file" type="file" accept=".txt,.csv,text/plain,text/csv" onchange={read} /></label></p>
      {#if demo}<p class="hint">Sample barcodes to try: <button class="link" onclick={() => lookup(BOOKS.map((b) => b.barcode).join('\n'))}>add all {BOOKS.length} sample books</button></p>{/if}
    {:else if tab === 'report'}
      {#if !canReports}
        <p>Your Koha account cannot run reports. Ask an administrator for the “Execute SQL reports” permission.</p>
      {:else if report}
        <button class="link" onclick={() => { report = null; told = { text: '', bad: false }; }}>‹ All reports</button>
        <h2>{report.name}</h2>
        {#if report.notes}<p class="hint">{report.notes}</p>{/if}
        <form onsubmit={(ev) => { ev.preventDefault(); work(run); }}>
          {#each report.params as p, i}
            <label>{p.label}
              {#if p.type === 'choice'}
                <select id="q-{i}" bind:value={answers[p.name]}>{#if p.all}<option value="%">All</option>{/if}{#each p.options as o}<option value={o.value}>{o.label}</option>{/each}</select>
              {:else if p.type === 'many'}
                <select id="q-{i}" multiple required size="5" bind:value={answers[p.name]}>{#each p.options as o}<option value={o.value}>{o.label}</option>{/each}</select>
              {:else if p.type === 'list'}
                <textarea id="q-{i}" rows="5" required bind:value={answers[p.name]}></textarea>
              {:else}
                <input id="q-{i}" type={p.type === 'date' ? 'date' : 'text'} required={p.type === 'date'} bind:value={answers[p.name]} />
              {/if}
            </label>
          {/each}
          <button class="main" disabled={busy > 0}>{report.params.length ? 'Run report' : 'Run again'}</button>
        </form>
      {:else}
        <label for="find">Find a report by name or number</label>
        <input id="find" type="search" bind:value={search} />
        <ul class="pick">
          {#each shown as r (r.id)}
            <li><button onclick={() => pick(r)}><b>{r.name || `Report ${r.id}`}</b><span>{[r.group, `No. ${r.id}`, r.likely ? '' : 'May not list items'].filter(Boolean).join(', ')}</span></button></li>
          {:else}
            {#if reports}<li class="none">{reports.length ? 'No report matches.' : 'Koha has no saved reports yet.'}</li>{/if}
          {/each}
        </ul>
        <p class="hint">A report needs a column named barcode or itemnumber.</p>
      {/if}
    {:else}
      <ul class="pick">
        {#each batches ?? [] as b (b.id)}
          <li><button onclick={() => work(async () => take(await api.batch(b.id), b.name || `Batch ${b.id}`))}><b>{b.name || `Batch ${b.id}`}</b><span>{plural(b.items, 'item')}{b.changed ? `, changed ${b.changed}` : ''}</span></button></li>
        {:else}
          {#if batches}<li class="none">Koha’s label creator has no batches.</li>{/if}
        {/each}
      </ul>
    {/if}

    <p class={['told', { bad: told.bad }]} role="status">{busy ? 'Asking Koha…' : told.text}</p>
    {#if missing.length}
      <div class="missing">
        <h3>Not in Koha: {missing.length}</h3>
        <p class="codes">{missing.slice(0, 30).join(', ')}{missing.length > 30 ? ` and ${missing.length - 30} more` : ''}</p>
        <div class="row wrap">
          <button onclick={numbersOnly}>Print the numbers anyway</button>
          <button onclick={() => (missing = [])}>Leave them out</button>
        </div>
      </div>
    {/if}
  </section>

  <section class="list" aria-label="Items to print">
    <div class="listhead">
      <h2>{list.length ? `${plural(total, 'label')} to print` : 'No items yet'}</h2>
      {#if list.length}
        <button onclick={() => { onchange([]); missing = []; }}>Clear the list</button>
        <button class={{ main: !labels.length }} onclick={onnext}>Design the label</button>
      {/if}
    </div>
    {#if list.length}
      <p class="hint">Uses {sheets}.</p>
      {#if labels.length}
        <h3>Print with a saved label</h3>
        <SavedLabels {labels} item={list[0].item} {stockOf} onpick={onlabel} />
      {/if}
      <div class="scroll">
        <table>
          <thead><tr><th>Barcode</th><th>Call number</th><th>Title</th><th>Copies</th><th></th></tr></thead>
          <tbody>
            {#each list.slice(0, 500) as r (r.key)}
              <tr>
                <td>{r.item.barcode || 'None'}</td><td>{r.item.callnumber}</td><td>{r.item.title}</td>
                <td><input type="number" min="1" max="99" aria-label="Copies of {r.item.barcode}" value={r.copies}
                  onchange={(ev) => { const copies = Math.min(99, Math.max(1, Math.round(+ev.target.value) || 1)); ev.target.value = copies; onchange(list.map((x) => (x.key === r.key ? { ...x, copies } : x))); }} /></td>
                <td><button aria-label="Remove {r.item.barcode}" onclick={() => onchange(list.filter((x) => x.key !== r.key))}>Remove</button></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if list.length > 500}<p class="hint">Showing the first 500. All {list.length.toLocaleString()} will print.</p>{/if}
    {:else}
      <p class="hint">Scan, paste, or run a report, and the items appear here.</p>
    {/if}
  </section>
</div>
