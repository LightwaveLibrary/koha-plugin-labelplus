// Thin wrapper over the Rust core, which speaks JSON.
import init, * as core from './core/labelplus_core.js';

export const load = () => init();
export const stocks = () => JSON.parse(core.stocks());
export const renderLabel = (design, item) => JSON.parse(core.render_label(JSON.stringify(design), JSON.stringify(item)));
export const check = (design, items) => JSON.parse(core.check(JSON.stringify(design), JSON.stringify(items)));
export const renderPdf = (design, items, options) => core.render_pdf(JSON.stringify(design), JSON.stringify(items), JSON.stringify(options));
