<h1><picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/label-plus-logo-reversed.svg">
  <img src="brand/label-plus-logo.svg" alt="Label Plus" width="327" height="48">
</picture></h1>

Barcode and spine labels for Koha, designed by dragging fields onto the label.
Add items by scanning, pasting, running a saved report or opening a Koha label batch; design; print.

Home page: https://koha.pro/labelplus

Tested on Koha 26.05.06.

## Install

1. In Koha, go to Administration > Manage plugins > Upload plugin, and choose the `.kpz` file. `enable_plugins` must be on in `koha-conf.xml`.
2. If the page stays on "Loading", restart Plack.
3. Open it from Tools > Tool plugins > Label Plus.

Staff need the `plugins: tool` and `tools: label_creator` permissions, and `reports: execute_reports` to run reports.

If the staff interface enforces a content security policy, add `'wasm-unsafe-eval'` to `script-src` in the intranet `csp_header_value`.

## Reports

A report needs a column named `barcode` or `itemnumber`. Koha's `[[itemnumber|Label]]` form works too. Up to 5,000 rows are used.

## Images

Add a PNG, JPG or SVG with "Add an image", or drop the file on the label. Images sit behind the text and barcode, and opacity can be set from 5% to 100%. They are stored inside the saved label as a PNG or JPEG of up to 1,200 pixels. An SVG is turned into a PNG in the browser, and the SVG itself is never stored.

## Non-printing characters

"Remove non-printing characters from Koha fields" is on by default. It drops invisible characters, such as control codes and MARC's sorting marks, from the text on labels. It never changes barcodes or Koha records. Letters that the label font lacks still get a warning that names the character.

## Layout

- `core/`: Rust. Text, barcodes, sheet sizes, checks and PDF. The preview and the PDF use the same outlines.
- `ui/`: Svelte 5. Without Koha it runs as a demo with sample books.
- `plugin/`: Perl. Item lookup, reports, batches and saved designs.

`./build-plugin.sh` builds everything into `release/`. It needs Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.131, Node and zip.
Tests: `cd core && cargo test`.

## Known gaps

- Avery 5195, 5294, 22807, 5390 and 5392 are missing, because no reliable measurements were found. Other sizes come from the gLabels list, except 5160 and 5167, which use the usual Word margins.
- The label font covers Latin, Greek and Cyrillic. Titles in other scripts are flagged, not printed correctly.

## License

GNU General Public License, version 3 or later. See `LICENSE`. The bundled fonts have their own licenses, next to the font files.
