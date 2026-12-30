export const FIELDS = [
  { field: 'barcode', name: 'Barcode' },
  { field: 'number', name: 'Barcode number' },
  { field: 'callnumber', name: 'Call number' },
  { field: 'title', name: 'Title' },
  { field: 'author', name: 'Author' },
  { field: 'library', name: 'Library name' },
  { field: 'collection', name: 'Collection' },
  { field: 'location', name: 'Shelving location' },
  { field: 'text', name: 'Custom text' },
  { field: 'volume', name: 'Volume', more: true },
  { field: 'copy', name: 'Copy number', more: true },
  { field: 'itemtype', name: 'Item type', more: true },
  { field: 'collectioncode', name: 'Collection code', more: true },
  { field: 'locationcode', name: 'Location code', more: true },
  { field: 'image', name: 'Image', file: true },
];
export const nameOf = (e) => (e.field === 'text' ? `“${e.text || 'Empty text'}”` : e.field === 'image' ? `Image ${e.text}`.trim() : FIELDS.find((f) => f.field === e.field).name);

const round = (n) => Math.round(n * 1000) / 1000;
let n = 0;
export const newId = () => `e${Date.now().toString(36)}${(n++).toString(36)}`;

/** A new field with sensible settings for the label it lands on. */
export function make(field, stock, over = {}) {
  const small = stock.h < 0.7;
  const base = {
    id: newId(), field, x: 0, y: 0, rotate: 0, size: small ? 7 : 9, bold: false, align: 'center',
    split: 'none', overflow: 'shorten', symbology: stock.w < 2.2 ? 'code128' : 'code39', text: '',
    w: round(Math.min(stock.w * 0.85, 2.4)), h: small ? 0.13 : 0.18,
  };
  if (field === 'barcode') Object.assign(base, { w: round(Math.min(stock.w * 0.92, 2.45)), h: round(Math.min(stock.h * 0.45, 0.6)) });
  if (field === 'number') Object.assign(base, { overflow: 'shrink' });
  if (field === 'callnumber') Object.assign(base, {
    overflow: 'shrink', bold: true, split: small ? 'none' : 'lc', size: small ? 10 : 11,
    w: round(Math.min(stock.w * 0.6, 1.2)), h: round(Math.min(stock.h * 0.88, 0.9)),
  });
  if (field === 'text') Object.assign(base, { text: 'Your text', overflow: 'shrink' });
  if (field === 'image') {
    const k = Math.min((stock.w * 0.5) / over.iw, (stock.h * 0.6) / over.ih);
    Object.assign(base, { opacity: 1, w: round(over.iw * k), h: round(over.ih * k) });
  }
  const e = { ...base, ...over };
  return { ...e, x: over.x ?? round((stock.w - e.w) / 2), y: over.y ?? round((stock.h - e.h) / 2) };
}

/** Starting designs, sized to whichever label is selected. */
export const PRESETS = [
  { id: 'barcode', name: 'Barcode label', build(s) {
    const pad = Math.max(0.05, s.h * 0.06), H = Math.min(s.h, 2) - 2 * pad, top = (s.h - H) / 2;
    if (s.h < 0.7) return [
      make('barcode', s, { y: round(top), h: round(H * 0.68) }),
      make('number', s, { y: round(top + H * 0.7), h: round(H * 0.3), size: 8 }),
    ];
    const k = Math.min(1.4, H / 0.88);
    return [
      make('library', s, { y: round(top), h: round(H * 0.17), size: round(8 * k), bold: true }),
      make('barcode', s, { y: round(top + H * 0.2), h: round(H * 0.44) }),
      make('number', s, { y: round(top + H * 0.65), h: round(H * 0.17), size: round(9 * k) }),
      make('title', s, { y: round(top + H * 0.83), h: round(H * 0.17), size: round(8 * k) }),
    ];
  } },
  { id: 'spine', name: 'Spine label', build: (s) => [make('callnumber', s)] },
  { id: 'both', name: 'Spine and barcode', build(s) {
    const a = round(s.w * 0.27), gap = s.w * 0.02;
    return [
      make('callnumber', s, { x: 0.05, w: a, size: s.h < 0.7 ? 7 : 9 }),
      make('barcode', s, { x: round(0.05 + a + gap), w: round(s.w - a - gap - 0.1), y: round(s.h * 0.12), h: round(Math.min(s.h * 0.5, 0.7)), symbology: 'code128' }),
      make('number', s, { x: round(0.05 + a + gap), w: round(s.w - a - gap - 0.1), y: round(s.h * 0.12 + Math.min(s.h * 0.5, 0.7) + 0.02), h: s.h < 0.7 ? 0.13 : 0.18, size: s.h < 0.7 ? 7 : 9 }),
    ];
  } },
  { id: 'blank', name: 'Blank label', build: () => [] },
];

/** Moves a design to another label size, keeping its proportions. */
export function rescale(elements, a, b) {
  const kx = b.w / a.w, ky = b.h / a.h, k = Math.min(kx, ky);
  return elements.map((e) => e.field === 'image'
    // A picture keeps its shape, around the same centre.
    ? { ...e, w: round(e.w * k), h: round(e.h * k), x: round((e.x + e.w / 2) * kx - (e.w * k) / 2), y: round((e.y + e.h / 2) * ky - (e.h * k) / 2) }
    : ({ ...e, x: round(e.x * kx), y: round(e.y * ky), w: round(e.w * kx), h: round(e.h * ky), size: Math.max(5, Math.min(72, Math.round(e.size * k * 2) / 2)) }));
}

const lib = 'Maple Street Library';
const CODES = { 'Adult fiction': 'AF', 'Young adult': 'YA', Science: 'SCI', 'Picture books': 'PIC', Cooking: 'COOK', Children: 'CH', 'Reference desk': 'REF' };
export const BOOKS = [
  ['31234000104512', 'PS3563.O8749 B4 1987', 'Beloved', 'Morrison, Toni', 'FIC', 'Adult fiction'],
  ['31234000104520', '813.54 LEG', 'A Wizard of Earthsea', 'Le Guin, Ursula K.', 'FIC', 'Young adult'],
  ['31234000104538', 'QH31.G58 A3 1971', 'In the Shadow of Man', 'Goodall, Jane', 'NFIC', 'Science'],
  ['31234000104546', 'PQ8180.17.A73 C513 1970', 'One Hundred Years of Solitude', 'García Márquez, Gabriel', 'FIC', 'Adult fiction'],
  ['31234000104553', 'E SEN', 'Where the Wild Things Are', 'Sendak, Maurice', 'EASY', 'Picture books'],
  ['31234000104561', '641.5 CHI', 'Mastering the Art of French Cooking', 'Child, Julia', 'NFIC', 'Cooking'],
  ['31234000104579', 'QB981 .H377 1988', 'A Brief History of Time: From the Big Bang to Black Holes', 'Hawking, Stephen', 'NFIC', 'Science'],
  ['31234000104587', 'J 398.2 HAM', 'The People Could Fly', 'Hamilton, Virginia', 'JNF', 'Children'],
  ['31234000104595', 'REF 423 MER', 'Merriam-Webster’s Collegiate Dictionary', 'Merriam-Webster', 'REF', 'Reference desk'],
  ['31234000104603', 'PR6068.O93 H37 1998', 'Harry Potter and the Chamber of Secrets', 'Rowling, J. K.', 'YA', 'Young adult'],
].map(([barcode, callnumber, title, author, collection, location]) => ({
  barcode, callnumber, title, author, location, library: lib, collectioncode: collection, locationcode: CODES[location],
  collection: { FIC: 'Fiction', NFIC: 'Non-fiction', EASY: 'Easy readers', JNF: 'Junior non-fiction', REF: 'Reference', YA: 'Young adult' }[collection],
  itemtype: 'Book', volume: '', copy: '1',
}));

export const PROBLEMS = {
  overflow: ['bad', 'does not fit its box'],
  'cannot-encode': ['bad', 'has characters this barcode type cannot hold. Try Code 128'],
  'narrow-bars': ['bad', 'has bars too thin to scan reliably. Widen it or try Code 128'],
  'off-label': ['bad', 'runs off the label'],
  'covers-barcode': ['bad', 'overlaps the barcode, so it may not scan'],
  'missing-glyph': ['bad', 'has a character the label font lacks'],
  'small-type': ['warn', 'shrinks below 6 pt, which is hard to read'],
  'near-edge': ['warn', 'is very close to the edge, where printers drift'],
  shortened: ['info', 'is shortened with “…”'],
  empty: ['info', 'is empty'],
  'behind-barcode': ['warn', 'is behind the barcode. Scan a printed test label before you print them all'],
  'low-res': ['warn', 'has few pixels for this size, so it may print blurry'],
};
