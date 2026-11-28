import { mkdir, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const root = fileURLToPath(new URL('../', import.meta.url));
const at = path => `${root}${path}`;
await mkdir(at('public/brand'), { recursive: true });
const metallic = await sharp(at('assets/brand/sources/symbol-metallic.png')).trim().png().toBuffer();
const flat = await sharp(at('assets/brand/sources/symbol-flat.png')).trim().png().toBuffer();
async function square(source, size, padding = 0.06, background) {
  const edge = Math.round(size * padding);
  let image = sharp(source).resize(size - edge * 2, size - edge * 2, { fit: 'contain', background: '#00000000' })
    .extend({ top: edge, bottom: edge, left: edge, right: edge, background: '#00000000' });
  const png = await image.png().toBuffer();
  return background ? sharp(png).flatten({ background }).removeAlpha().png().toBuffer() : png;
}
const app = await square(metallic, 1024, 0.08);
await writeFile(at('assets/brand/app-icon.png'), app);
await writeFile(at('public/brand/symbol.png'), await square(metallic, 128, 0));
await sharp(at('assets/brand/sources/logo-on-dark.png')).resize({ width: 640 }).webp({ quality: 90 }).toFile(at('public/brand/logo-on-dark.webp'));
for (const size of [32, 128, 256]) {
  await writeFile(at(`src-tauri/icons/${size}x${size}.png`), await sharp(app).resize(size, size).png().toBuffer());
}
await writeFile(at('src-tauri/icons/icon.png'), await sharp(app).resize(512).png().toBuffer());
const icoEntries = [];
for (const size of [16, 32, 48]) {
  const png = await square(flat, size, 0.03);
  await writeFile(at(`public/favicon-${size}.png`), png);
  icoEntries.push({ size, png });
}
const icoHeader = Buffer.alloc(6 + icoEntries.length * 16);
icoHeader.writeUInt16LE(1, 2);
icoHeader.writeUInt16LE(icoEntries.length, 4);
let offset = icoHeader.length;
icoEntries.forEach(({ size, png }, index) => {
  const entry = 6 + index * 16;
  icoHeader[entry] = size; icoHeader[entry + 1] = size;
  icoHeader.writeUInt16LE(1, entry + 4); icoHeader.writeUInt16LE(32, entry + 6);
  icoHeader.writeUInt32LE(png.length, entry + 8); icoHeader.writeUInt32LE(offset, entry + 12);
  offset += png.length;
});
await writeFile(at('public/favicon.ico'), Buffer.concat([icoHeader, ...icoEntries.map(entry => entry.png)]));
// SVG container preserves the supplied raster identity; this is not a vector tracing.
const favicon = await square(flat, 128, 0.03);
await writeFile(at('public/favicon.svg'), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><image width="128" height="128" href="data:image/png;base64,${favicon.toString('base64')}"/></svg>\n`);
await writeFile(at('public/apple-touch-icon.png'), await square(metallic, 180, 0.08, '#202226'));
for (const size of [192, 512]) await writeFile(at(`public/icon-${size}.png`), await square(metallic, size, 0.08));
// Modern ICNS stores PNG representations at 1x and Retina sizes.
const chunks = [];
for (const [type, size] of [['ic07', 128], ['ic08', 256], ['ic09', 512], ['ic10', 1024], ['ic11', 32], ['ic12', 64], ['ic13', 256], ['ic14', 512]]) {
  const png = await sharp(app).resize(size, size).png().toBuffer();
  const header = Buffer.alloc(8); header.write(type); header.writeUInt32BE(png.length + 8, 4);
  chunks.push(header, png);
}
const icnsHeader = Buffer.alloc(8); icnsHeader.write('icns');
icnsHeader.writeUInt32BE(8 + chunks.reduce((sum, chunk) => sum + chunk.length, 0), 4);
await writeFile(at('src-tauri/icons/icon.icns'), Buffer.concat([icnsHeader, ...chunks]));
await writeFile(at('public/site.webmanifest'), JSON.stringify({
  name: 'Kubo', short_name: 'Kubo', lang: 'es', display: 'browser', start_url: '/',
  description: 'Vista de desarrollo de Kubo. El diagnóstico requiere la aplicación de escritorio.',
  theme_color: '#202226', background_color: '#202226',
  icons: [192, 512].map(size => ({ src: `/icon-${size}.png`, sizes: `${size}x${size}`, type: 'image/png' })),
}, null, 2) + '\n');
console.log('Brand generated from supplied originals: PNG, SVG raster container, ICO, ICNS, WebP and manifest.');
