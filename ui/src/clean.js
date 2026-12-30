// Characters with nothing to print: control codes, zero-width and direction marks, and the
// "ignore when sorting" marks around leading articles in MARC records. Real letters that the
// label font lacks are not here, so the designer still warns about them.
const GAP = /[\t\n\v\f\r\x85\u2028\u2029]+/gu;
const HIDDEN = /[\p{Cc}\p{Default_Ignorable_Code_Point}\uFFF9-\uFFFB]/gu;
const strip = (s) => s.replace(GAP, ' ').replace(HIDDEN, '');

/** The same item when there is nothing to remove. The barcode must scan as Koha has it, so it is never changed. */
export function clean(item) {
  let out = item;
  for (const [k, v] of Object.entries(item)) {
    if (k === 'barcode' || typeof v !== 'string') continue;
    const s = strip(v);
    if (s !== v) out = { ...out, [k]: s };
  }
  return out;
}
