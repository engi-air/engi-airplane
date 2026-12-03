// Rebuild the offline browser distribution with npm ci --ignore-scripts, then node build.mjs.
import {build} from 'esbuild';
import {fileURLToPath} from 'node:url';
import {readFileSync, writeFileSync, mkdirSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
const root = fileURLToPath(new URL('../../', import.meta.url));
const result = await build({
  absWorkingDir: root + 'tools/diffs', entryPoints: ['entry.js'],
  outfile: root + 'src/web/vendor/pierre-diffs.js',
  bundle: true, format: 'iife', target: 'safari16', minify: true,
  legalComments: 'eof', metafile: true,
  alias: {
    '@pierre/highlights/themes/loader': root + 'tools/diffs/unused-backend.js',
    'shiki/engine/oniguruma': root + 'tools/diffs/unused-backend.js',
    'shiki/wasm': root + 'tools/diffs/unused-backend.js',
  },
  plugins: [{name: 'javascript-highlighting-only', setup(builder) {
    builder.onResolve({filter: /\/backends\/highlights\.js$/}, () => ({path: root + 'tools/diffs/unused-backend.js'}));
  }}],
});
mkdirSync(root + 'build', {recursive:true});
writeFileSync(root + 'build/diffs-bundle-analysis.json', JSON.stringify(result.metafile, null, 2));
const bytes = readFileSync(root + 'src/web/vendor/pierre-diffs.js');
console.log(`Pierre Diffs: ${bytes.length} bytes, ${gzipSync(bytes).length} gzip bytes`);

// Include the licenses of packages that actually contributed code to this bundle.
const packages = new Map();
for (const source of Object.keys(result.metafile.inputs)) {
  let directory = new URL(source, new URL('./', import.meta.url));
  directory = new URL('./', directory);
  while (directory.pathname !== '/') {
    try {
      const info = JSON.parse(readFileSync(new URL('package.json', directory)));
      if (info.name) {
        if (!info.private) packages.set(directory.href, info);
        break;
      }
    } catch {}
    directory = new URL('../', directory);
  }
}
const notices = [];
const {readdirSync} = await import('node:fs');
for (const [location, info] of [...packages].sort()) {
  notices.push(`${info.name} ${info.version} — ${info.license || 'see package license'}\n`);
  for (const file of readdirSync(new URL(location), {withFileTypes:true})) {
    if (file.isFile() && /^(license|licence|copying|notice)/i.test(file.name)) {
      notices.push(readFileSync(new URL(file.name, location), 'utf8'));
    }
  }
  notices.push('\n' + '-'.repeat(72) + '\n');
}
writeFileSync(root + 'src/web/vendor/pierre-diffs.LICENSE', notices.join('\n'));
