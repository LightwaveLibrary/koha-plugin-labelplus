// Koha's data, or a stand-in with sample books when the page runs on its own.
import { BOOKS } from './fields.js';

const root = document.getElementById('app');
const BASE = root.dataset.api;
export const demo = !BASE;
export const canLabels = demo || root.dataset.canLabels === '1';
export const canReports = demo || root.dataset.canReports === '1';

async function call(path, method = 'GET', body) {
  let r;
  try {
    r = await fetch(BASE + path, {
      method, credentials: 'same-origin',
      headers: { Accept: 'application/json', ...(body && { 'Content-Type': 'application/json' }) },
      body: body && JSON.stringify(body),
    });
  } catch { throw new Error('Koha did not answer. Check your connection and try again.'); }
  if (r.status === 204) return null;
  const data = await r.json().catch(() => null);
  if (r.ok) return data;
  if (r.status === 401) throw new Error('Your Koha session has ended. Sign in again in another tab, then retry.');
  if (r.status === 403) throw new Error('Your Koha account does not have permission for this.');
  throw new Error(data?.error || `Koha returned an error (${r.status}).`);
}

const live = {
  /** Large lists go in parts, so that no single request runs long. */
  async items(barcodes) {
    const out = { items: [], missing: [] };
    for (let i = 0; i < barcodes.length; i += 1000) {
      const part = await call('/items', 'POST', { barcodes: barcodes.slice(i, i + 1000) });
      out.items.push(...part.items);
      out.missing.push(...part.missing);
    }
    return out;
  },
  reports: () => call('/reports'),
  report: (id) => call(`/reports/${id}`),
  run: (id, params) => call(`/reports/${id}/run`, 'POST', { params }),
  batches: () => call('/batches'),
  batch: (id) => call(`/batches/${id}`),
  designs: () => call('/designs'),
  saveDesign: (id, name, design) => call(id ? `/designs/${id}` : '/designs', id ? 'PUT' : 'POST', { name, design }),
  deleteDesign: (id) => call(`/designs/${id}`, 'DELETE'),
};

const KEY = 'labelplus-designs';
const read = () => { try { return JSON.parse(localStorage.getItem(KEY)) ?? []; } catch { return []; } };
const write = (d) => { try { localStorage.setItem(KEY, JSON.stringify(d)); } catch { throw new Error('This browser has no room left for saved labels. Delete one and try again.'); } };
const pack = (items, missing = []) => ({ items: structuredClone(items), missing });
const REPORTS = [
  { id: 1, name: 'Items added in the last 7 days', group: 'Cataloging', likely: true },
  { id: 2, name: 'Items by shelving location', group: 'Cataloging', likely: true },
  { id: 3, name: 'Checkouts by month', group: 'Circulation', likely: false },
];
const sample = {
  async items(barcodes) {
    const hit = new Map(BOOKS.map((b) => [b.barcode, b]));
    return pack(barcodes.filter((b) => hit.has(b)).map((b) => hit.get(b)), barcodes.filter((b) => !hit.has(b)));
  },
  reports: async () => REPORTS,
  report: async (id) => ({ ...REPORTS.find((r) => r.id === id), notes: '', params: id === 2
    ? [{ name: 'loc', label: 'Shelving location', type: 'choice', all: true, options: [...new Set(BOOKS.map((b) => b.location))].map((v) => ({ value: v, label: v })) }] : [] }),
  async run(id, params) {
    if (id === 3) throw new Error('This report has no barcode or itemnumber column, so there is nothing to print.');
    return pack(id === 1 ? BOOKS.slice(0, 6) : BOOKS.filter((b) => params.loc === '%' || b.location === params.loc));
  },
  batches: async () => [{ id: 4, name: 'Book sale returns', items: 3, changed: '' }],
  batch: async () => pack(BOOKS.slice(6, 9)),
  designs: async () => read(),
  async saveDesign(id, name, design) {
    const d = { id: id || Date.now(), name, design };
    write([...read().filter((x) => x.id !== d.id), d]);
    return d;
  },
  deleteDesign: async (id) => write(read().filter((x) => x.id !== id)),
};

export const api = demo ? sample : live;
