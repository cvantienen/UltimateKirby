import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdir, rm, symlink, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { randomUUID } from 'node:crypto';
import { createLocalAssets, catalog, fighterAssetForKind, localAssets } from './local-assets.mjs';
import { createDashboard } from './server.mjs';

const portrait = slug => ({ path: `characterart/${slug}.webp`, category: 'fighter-art', fighterSlug: slug, moveName: null, previewOnly: false });

async function fixture(t) {
  const root = path.resolve(`autosmash/dashboard/.asset-test-${randomUUID()}`);
  await mkdir(path.join(root, 'characterart'), { recursive: true });
  t.after(() => rm(root, { recursive: true, force: true }));
  await writeFile(path.join(root, 'characterart/kirby.webp'), 'test image');
  return root;
}

test('verified native kinds select exact downloaded portraits, never generic Mii or enemy art', () => {
  for (const [kind, slug] of [[6, 'kirby'], [36, 'pt_squirtle'], [37, 'pt_ivysaur'], [38, 'pt_charizard'], [72, 'mii_brawler'], [73, 'mii_swordfighter'], [74, 'mii_gunner'], [75, 'ice_climbers'], [76, 'ice_climbers'], [84, 'banjo_and_kazooie'], [87, 'minmin'], [90, 'pyra'], [91, 'mythra']]) {
    assert.equal(fighterAssetForKind(kind), `/local-assets/characterart/${slug}.webp`);
  }
  for (const kind of [77, 78, 79, 80, 94, 110, -1, null, '6', 6.5]) assert.equal(fighterAssetForKind(kind), null);
});

test('all downloaded rasters are inventoried; GIF labels come from move cards and remain previews', () => {
  assert.equal(catalog.assets.length, 245);
  assert.equal(catalog.counts.webp, 186);
  assert.equal(catalog.counts.gif, 53);
  assert.equal(catalog.counts.png, 5);
  assert.equal(catalog.counts.jpg, 1);
  assert.equal(catalog.counts.excludedSvg, 4);
  assert.equal(catalog.counts['stock-icon'], 0);
  const moves = catalog.assets.filter(asset => asset.category === 'move-reference');
  assert.equal(moves.length, 52);
  assert.ok(moves.every(asset => asset.moveName && asset.previewOnly));
  const chromJab = moves.find(asset => asset.path === 'hitboxes/chrom/ChromJab.gif');
  assert.equal(chromJab.moveName, 'Jab');
  assert.equal(catalog.stageImagesAvailable, false);
  assert.equal(catalog.itemImagesAvailable, false);
});

test('only exact allowlisted image URLs are readable; queries, traversal and SVG fail', async () => {
  const image = await localAssets.readImage('/local-assets/characterart/kirby.webp');
  assert.equal(image.type, 'image/webp');
  assert.ok(image.bytes.length > 0);
  for (const url of ['/local-assets/characterart/kirby.webp?x=1', '/local-assets/characterart/../kirby.webp', '/local-assets/%2e%2e/dashboard/server.mjs', '/local-assets/characterart%2Fkirby.webp', '/local-assets/characterart/%6birby.webp', '/local-assets/safari-pinned-tab.svg', '/local-assets/no-such.png']) {
    assert.equal(await localAssets.readImage(url), null, url);
  }
});

test('missing art and symlink files/directories are excluded, including replacements after startup', async t => {
  const root = await fixture(t);
  await symlink('kirby.webp', path.join(root, 'characterart/mario.webp'));
  await symlink('characterart', path.join(root, 'linked'));
  const assets = await createLocalAssets({ root, inventory: { assets: [portrait('kirby'), portrait('mario'), portrait('mythra'), { ...portrait('kirby'), path: 'linked/kirby.webp' }] } });
  assert.equal(assets.catalog.assets.length, 1);
  assert.equal(assets.fighterAssetForKind(91), null);
  assert.equal(assets.fighterAssetForKind(0), null);
  await rm(path.join(root, 'characterart/kirby.webp'));
  await writeFile(path.join(root, 'replacement.webp'), 'not allowlisted');
  await symlink('../replacement.webp', path.join(root, 'characterart/kirby.webp'));
  assert.equal(await assets.readImage('/local-assets/characterart/kirby.webp'), null);
});

test('loopback dashboard exposes catalog/images with restrictive CSP and rejects cross-origin access', async t => {
  const worker = { rate: 100, example: 42n, start() {}, async stop() {}, metrics() { return {}; } };
  const operations = { state: {}, stop() {} };
  const dashboard = await createDashboard({ port: 0, worker, operations });
  t.after(() => dashboard.stop());
  const metadata = await fetch(`${dashboard.origin}/api/assets`);
  assert.equal(metadata.status, 200);
  assert.equal((await metadata.json()).assets.length, 245);
  const image = await fetch(`${dashboard.origin}/local-assets/characterart/kirby.webp`);
  assert.equal(image.status, 200);
  assert.equal(image.headers.get('content-type'), 'image/webp');
  assert.match(image.headers.get('content-security-policy'), /img-src 'self'/);
  assert.match(image.headers.get('content-security-policy'), /object-src 'none'/);
  assert.equal(image.headers.get('cross-origin-resource-policy'), 'same-origin');
  assert.equal((await fetch(`${dashboard.origin}/local-assets/characterart/kirby.webp?bad=1`)).status, 404);
  assert.equal((await fetch(`${dashboard.origin}/api/assets`, { headers: { Origin: 'https://unrelated.example' } })).status, 403);
});
