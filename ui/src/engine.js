// Thin wrapper over the Rust core, which speaks JSON.
import init, * as core from './core/labelplus_core.js';
import { isPicture } from './pictures.js';

// Only the PDF needs the pictures themselves. Everything else runs on each drag, so it gets a stand-in.
const lean = (d) => JSON.stringify({ ...d, elements: d.elements.map((e) => (e.image ? { ...e, image: '-' } : e)) });

export const load = () => init();
export const stocks = () => JSON.parse(core.stocks());
/** What to draw, images first. Each has path data, or a picture with its matrix. */
export const renderLabel = (design, item) => {
  const views = JSON.parse(core.render_label(lean(design), JSON.stringify(item))).map((v, i) => {
    const e = design.elements[i];
    return v.m ? { ...v, href: isPicture(e.image) ? e.image : '', opacity: e.opacity ?? 1 } : v;
  });
  return [...views.filter((v) => v.m), ...views.filter((v) => !v.m)];
};
export const check = (design, items) => JSON.parse(core.check(lean(design), JSON.stringify(items)));
export const renderPdf = (design, items, options) => core.render_pdf(JSON.stringify(design), JSON.stringify(items), JSON.stringify(options));
