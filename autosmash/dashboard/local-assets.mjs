import { constants } from 'node:fs';
import { lstat, open, readFile, readdir, realpath } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const LOCAL_DIRECTORY = path.resolve(DIRECTORY, '../ultimateframedata.com');
const IMAGE_TYPES = { '.webp': 'image/webp', '.gif': 'image/gif', '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg' };
export const assetNotice = 'Personal local reference display only; no redistribution license granted. GIFs illustrate moves, not synchronized gameplay.';

// These slugs follow the verified native-kind table, not the website's roster order.
const NATIVE_SLUGS = [
  'mario', 'donkey_kong', 'link', 'samus', 'dark_samus', 'yoshi', 'kirby', 'fox', 'pikachu', 'luigi', 'ness', 'captain_falcon',
  'jigglypuff', 'peach', 'daisy', 'bowser', 'sheik', 'zelda', 'dr_mario', 'pichu', 'falco', 'marth', 'lucina', 'young_link',
  'ganondorf', 'mewtwo', 'roy', 'chrom', 'mr_game_and_watch', 'meta_knight', 'pit', 'dark_pit', 'zero_suit_samus', 'wario',
  'snake', 'ike', 'pt_squirtle', 'pt_ivysaur', 'pt_charizard', 'diddy_kong', 'lucas', 'sonic', 'king_dedede', 'olimar', 'lucario',
  'rob', 'toon_link', 'wolf', 'villager', 'mega_man', 'wii_fit_trainer', 'rosalina_and_luma', 'little_mac', 'greninja', 'palutena',
  'pac_man', 'robin', 'shulk', 'bowser_jr', 'duck_hunt', 'ryu', 'ken', 'cloud', 'corrin', 'bayonetta', 'inkling', 'ridley', 'simon',
  'richter', 'king_k_rool', 'isabelle', 'incineroar', 'mii_brawler', 'mii_swordfighter', 'mii_gunner', 'ice_climbers', 'ice_climbers',
  null, null, null, null, 'piranha_plant', 'joker', 'hero', 'banjo_and_kazooie', 'terry', 'byleth', 'minmin', 'steve', 'sephiroth',
  'pyra', 'mythra', 'kazuya', 'sora'
];

function safePath(relativePath) {
  return typeof relativePath === 'string' && relativePath.length > 0 && !relativePath.includes('\\') &&
    relativePath.split('/').every(part => /^[a-zA-Z0-9_.-]+$/.test(part) && part !== '.' && part !== '..');
}

export function localAssetUrl(relativePath) {
  if (!safePath(relativePath) || !IMAGE_TYPES[path.extname(relativePath).toLowerCase()]) return null;
  return `/local-assets/${relativePath.split('/').map(encodeURIComponent).join('/')}`;
}

// Check each component: a regular image behind a symlinked directory is not a local allowlisted asset.
async function verifyImage(root, relativePath) {
  if (!localAssetUrl(relativePath)) return false;
  try {
    let current = root;
    const rootInfo = await lstat(current);
    if (!rootInfo.isDirectory() || rootInfo.isSymbolicLink()) return false;
    const parts = relativePath.split('/');
    for (let index = 0; index < parts.length; index += 1) {
      current = path.join(current, parts[index]);
      const info = await lstat(current);
      if (info.isSymbolicLink() || (index < parts.length - 1 ? !info.isDirectory() : !info.isFile())) return false;
    }
    const resolvedRoot = await realpath(root);
    const resolvedFile = await realpath(current);
    return resolvedFile.startsWith(`${resolvedRoot}${path.sep}`);
  } catch { return false; }
}

function countAssets(assets, excludedImages) {
  const counts = { total: assets.length, 'fighter-art': 0, 'stock-icon': 0, 'move-reference': 0, 'site-image': 0, excludedSvg: excludedImages.length };
  for (const asset of assets) {
    counts[asset.category] += 1;
    const extension = path.extname(asset.path).slice(1).toLowerCase();
    counts[extension] = (counts[extension] ?? 0) + 1;
  }
  return counts;
}

export async function createLocalAssets({ root = LOCAL_DIRECTORY, inventory } = {}) {
  inventory ??= JSON.parse(await readFile(path.join(DIRECTORY, 'asset-catalog.json'), 'utf8'));
  const assets = [];
  const routes = new Map();
  for (const entry of inventory.assets) {
    const url = localAssetUrl(entry.path);
    if (!url || routes.has(url) || !await verifyImage(root, entry.path)) continue;
    const asset = { ...entry, url };
    assets.push(asset);
    routes.set(url, asset);
  }
  const excludedImages = inventory.excludedImages ?? [];
  const metadata = { assets, excludedImages, counts: countAssets(assets, excludedImages), notice: assetNotice,
    stageImagesAvailable: false, itemImagesAvailable: false };
  const portraits = new Map(assets.filter(asset => asset.category === 'fighter-art' && asset.path === `characterart/${asset.fighterSlug}.webp`).map(asset => [asset.fighterSlug, asset.url]));
  return {
    catalog: metadata,
    fighterAssetForKind(nativeKind) {
      if (!Number.isInteger(nativeKind) || nativeKind < 0 || nativeKind >= NATIVE_SLUGS.length) return null;
      return portraits.get(NATIVE_SLUGS[nativeKind]) ?? null;
    },
    async readImage(requestUrl) {
      // Exact raw URL lookup rejects queries, percent-encoded aliases, and every traversal spelling.
      const asset = routes.get(requestUrl);
      if (!asset || !await verifyImage(root, asset.path)) return null;
      let file;
      try {
        file = await open(path.join(root, asset.path), constants.O_RDONLY | constants.O_NOFOLLOW);
        if (!(await file.stat()).isFile()) return null;
        return { type: IMAGE_TYPES[path.extname(asset.path).toLowerCase()], bytes: await file.readFile() };
      } catch { return null; }
      finally { await file?.close(); }
    }
  };
}

// Generate metadata only: source artwork remains in its downloaded directory, never copied into the kit.
export async function inventoryLocalAssets(root = LOCAL_DIRECTORY) {
  const imagePaths = [];
  async function visit(relativeDirectory = '') {
    for (const entry of await readdir(path.join(root, relativeDirectory), { withFileTypes: true })) {
      if (entry.isSymbolicLink()) continue;
      const relativePath = path.posix.join(relativeDirectory, entry.name);
      if (entry.isDirectory()) await visit(relativePath);
      else if (entry.isFile() && (IMAGE_TYPES[path.extname(entry.name).toLowerCase()] || entry.name.endsWith('.svg'))) imagePaths.push(relativePath);
    }
  }
  await visit();
  const moveLabels = new Map();
  const fighterSlugs = new Set(imagePaths.filter(name => name.startsWith('hitboxes/')).map(name => name.split('/')[1]));
  for (const slug of fighterSlugs) {
    let html;
    try { html = await readFile(path.join(root, slug, 'index.html'), 'utf8'); } catch { continue; }
    for (const card of html.split(/<div\s+class="movecontainer"[^>]*>/).slice(1)) {
      const heading = card.match(/<div\s+class="movename"[^>]*>([\s\S]*?)<\/div>/)?.[1];
      if (!heading) continue;
      const moveName = heading.replace(/<[^>]+>/g, ' ').replace(/&amp;/g, '&').replace(/&#39;/g, "'").replace(/&nbsp;/g, ' ').replace(/\s+/g, ' ').trim();
      for (const image of card.matchAll(/\bsrc="(?:\.\.\/)?(hitboxes\/[^"?#]+\.gif)"/g)) moveLabels.set(image[1], moveName);
    }
  }
  const excludedImages = imagePaths.filter(name => name.endsWith('.svg')).sort();
  const assets = imagePaths.filter(name => localAssetUrl(name)).sort().map(relativePath => {
    const parts = relativePath.split('/');
    const isFighterArt = parts[0] === 'characterart' && path.basename(relativePath) !== 'allpanoramic.webp';
    const fighterSlug = isFighterArt ? path.basename(relativePath, '.webp') : parts[0] === 'hitboxes' ? parts[1] : null;
    const category = parts[0] === 'hitboxes' ? 'move-reference' : isFighterArt ? 'fighter-art' : 'site-image';
    return { path: relativePath, url: localAssetUrl(relativePath), category, fighterSlug,
      variant: parts[0] === 'characterart' && parts[1] === 'dark' ? 'dark' : 'default',
      moveName: moveLabels.get(relativePath) ?? null, previewOnly: relativePath.endsWith('.gif') };
  });
  return { assets, excludedImages, counts: countAssets(assets, excludedImages), notice: assetNotice };
}

export const localAssets = await createLocalAssets();
export const catalog = localAssets.catalog;
export const fighterAssetForKind = nativeKind => localAssets.fighterAssetForKind(nativeKind);
