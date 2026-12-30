// Turns an uploaded PNG, JPG or SVG into a plain PNG or JPEG of a sensible size.
// An SVG is only ever drawn as a picture, where the browser runs no scripts and loads
// nothing from outside, and the SVG file itself is never kept.
const SIDE = 1200;      // 300 dots per inch on a label 4 in wide
const ROOM = 300_000;   // characters, so saved labels stay quick to load
export const ACCEPT = '.png,.jpg,.jpeg,.svg,image/png,image/jpeg,image/svg+xml';
export const isPicture = (url) => /^data:image\/(png|jpeg);base64,/.test(url ?? '');

const kindOf = (file) => {
  const name = file.name.toLowerCase();
  if (file.type === 'image/svg+xml' || name.endsWith('.svg')) return 'svg';
  if (/^image\/(png|jpeg)$/.test(file.type) || /\.(png|jpe?g)$/.test(name)) return 'photo';
  return null;
};

async function drawSvg(text) {
  const doc = new DOMParser().parseFromString(text, 'image/svg+xml'), root = doc.documentElement;
  if (root.localName !== 'svg' || doc.querySelector('parsererror')) throw new Error('This SVG file is damaged.');
  const box = (root.getAttribute('viewBox') ?? '').trim().split(/[\s,]+/).map(Number);
  const fixed = (k) => { const v = root.getAttribute(k) ?? ''; return v.includes('%') ? NaN : parseFloat(v); };
  let w = fixed('width'), h = fixed('height');
  const framed = box.length === 4 && box[2] > 0 && box[3] > 0;
  if (!(w > 0 && h > 0)) [w, h] = framed ? box.slice(2) : [300, 150];
  if (!framed) root.setAttribute('viewBox', `0 0 ${w} ${h}`);
  // Vector art has no size of its own, so draw it as large as we keep.
  const k = SIDE / Math.max(w, h);
  root.setAttribute('width', w * k);
  root.setAttribute('height', h * k);
  const img = new Image();
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(new XMLSerializer().serializeToString(doc))}`;
  await img.decode();
  return [img, w * k, h * k];
}

export async function readPicture(file) {
  const kind = kindOf(file);
  if (!kind) throw new Error('Choose a PNG, JPG or SVG file.');
  if (file.size > 25e6) throw new Error('This file is over 25 MB. Choose a smaller one.');
  let source, w, h;
  try {
    if (kind === 'svg') [source, w, h] = await drawSvg(await file.text());
    else { source = await createImageBitmap(file); ({ width: w, height: h } = source); }
  } catch (e) { throw new Error(e.message.startsWith('This SVG') ? e.message : 'The browser could not read this image.'); }
  const canvas = document.createElement('canvas');
  for (let k = Math.min(1, SIDE / Math.max(w, h)); ; k *= 0.8) {
    canvas.width = Math.max(1, Math.round(w * k));
    canvas.height = Math.max(1, Math.round(h * k));
    const c = canvas.getContext('2d', { willReadFrequently: true });
    c.imageSmoothingQuality = 'high';
    c.drawImage(source, 0, 0, canvas.width, canvas.height);
    const px = c.getImageData(0, 0, canvas.width, canvas.height).data;
    let clear = false, seen = false;
    for (let i = 3; i < px.length; i += 4) { if (px[i] < 255) clear = true; if (px[i]) seen = true; }
    if (!seen) throw new Error('This image is empty.');
    let image = canvas.toDataURL('image/png');
    if (!clear && image.length > ROOM) image = canvas.toDataURL('image/jpeg', 0.9);
    if (image.length <= ROOM || Math.max(canvas.width, canvas.height) < 100) return { image, iw: canvas.width, ih: canvas.height, text: file.name.slice(0, 80) };
  }
}
