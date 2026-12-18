import { execFileSync } from 'node:child_process';
import { appendFileSync, lstatSync, readFileSync } from 'node:fs';
import { extname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

const media = /\.(?:png|jpe?g|webp|gif|bmp|tiff?|psd|tga|svg|ogg|wav|mp3|flac|m4a|mp4|webm|glb|gltf|fbx|obj|blend|anim|otf|ttf|woff2?)$/i;
// Only the known evidence and standalone NPC gallery layouts have non-media companions.
const evidence = /^Docs\/assets\/evidence\/[\w-]+\/prompt\.txt$/;
const gallery = /^Docs\/assets\/npc\/[\w-]+\/(?:index\.html|roster\.js|style\.css|mapping\.csv|REPORT(?:\.ko)?\.md|(?:generation|preflight)\.json)$/;

export function isAsset(path) {
  if (path.startsWith('Docs/assets/')) return media.test(path) || evidence.test(path) || gallery.test(path);
  if (/^web\/public\/(assets|icons)\//.test(path)) return media.test(path);
  return /^Assets\/(?!_Game\/|Settings\/|StreamingAssets\/Data\/)/.test(path)
    && media.test(path.replace(/\.meta$/, ''));
}

// null means CI must keep the full gate, including when the base is unavailable.
export function assetPaths(cwd, before, after, defaultBranch) {
  const git = (...args) => execFileSync('git', args, {
    cwd, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024, stdio: ['ignore', 'pipe', 'pipe'],
  });
  const sha = /^[a-f0-9]{40}$/;
  if (!sha.test(before) || !sha.test(after)) return null;
  try {
    if (git('rev-parse', 'HEAD').trim() !== after) return null;
    if (before === '0'.repeat(40)) {
      const bases = git('merge-base', '--all', after, 'refs/remotes/origin/' + defaultBranch).trim();
      if (!sha.test(bases)) return null;
      before = bases;
    }
    git('merge-base', '--is-ancestor', before, after);
    // Inspect every commit, even reverted edits. A rename contributes both paths.
    const log = git('log', '--format=', '--name-only', '-z', '--no-renames',
      '--diff-merges=first-parent', before + '..' + after);
    const paths = [...new Set(log.split('\0').filter(Boolean))];
    if (!paths.length || paths.some(path => path.includes('\uFFFD') || !isAsset(path))) return null;
    // A symlink or submodule must never be treated as a media file.
    const entries = git('ls-tree', '-rz', after).split('\0');
    const changed = new Set(paths);
    for (const entry of entries) {
      const path = entry.slice(entry.indexOf('\t') + 1);
      if (changed.has(path) && !entry.startsWith('100644 blob ')) return null;
    }
    return paths;
  } catch {
    console.log('Cannot establish the complete push range. Keeping full CI.');
    return null;
  }
}

const signatures = {
  '.png': '89504e470d0a1a0a', '.jpg': 'ffd8ff', '.jpeg': 'ffd8ff', '.gif': '47494638',
  '.webp': '52494646', '.wav': '52494646', '.ogg': '4f676753', '.glb': '676c5446',
};

export function validateAssets(root, paths) {
  for (const path of paths) {
    const file = join(root, path);
    const stat = lstatSync(file, { throwIfNoEntry: false });
    if (!stat) continue; // Deleted in the final tree.
    if (!stat.isFile() || !stat.size || stat.size > 5_000_000) throw new Error('Invalid asset size or type: ' + path);
    const data = readFileSync(file);
    const ext = extname(path).toLowerCase();
    if (data.subarray(0, 64).toString().startsWith('version https://git-lfs.github.com/')) {
      throw new Error('Unresolved Git LFS pointer: ' + path);
    }
    const magic = signatures[ext];
    if (magic && !data.subarray(0, 16).toString('hex').startsWith(magic)) {
      throw new Error('Incorrect file signature: ' + path);
    }
    if (ext === '.json' || ext === '.gltf') JSON.parse(data.toString('utf8').replace(/^\uFEFF/, ''));
    if (ext === '.js') {
      // The viewer's roster is data. Never execute a changed script to validate it.
      const match = data.toString('utf8').match(/^\s*const\s+roster\s*=\s*(\[[\s\S]*\])\s*;?\s*$/);
      if (!match || !Array.isArray(JSON.parse(match[1]))) throw new Error('Invalid roster data: ' + path);
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const event = JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, 'utf8'));
  const paths = event.forced ? null : assetPaths(process.cwd(), event.before, event.after, event.repository.default_branch);
  if (paths) {
    execFileSync('git', ['lfs', 'pull'], { stdio: 'inherit' });
    execFileSync('git', ['lfs', 'fsck', 'HEAD'], { stdio: 'inherit' });
    validateAssets(process.cwd(), paths);
    execFileSync(process.execPath, ['web/scripts/check-assets.mjs'], { stdio: 'inherit' });
    console.log('Asset checks passed for ' + paths.length + ' changed paths.');
  } else {
    console.log('Full CI required.');
  }
  appendFileSync(process.env.GITHUB_OUTPUT, 'assets_only=' + Boolean(paths) + '\n');
}
