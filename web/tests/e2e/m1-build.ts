import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';

const sha = (bytes: Buffer | string) => createHash('sha256').update(bytes).digest('hex');
const repo = resolve('..');
const git = (...args: string[]) => execFileSync('git', args, { cwd: repo, maxBuffer: 32 * 1024 * 1024 });

export function identifyBuild(mode: string) {
  const roots = ['engine', 'web', 'desktop', 'data'];
  const diff = git('diff', '--binary', 'HEAD', '--', ...roots);
  const untracked = git('ls-files', '--others', '--exclude-standard', '-z', '--', ...roots)
    .toString().split('\0').filter(Boolean).sort()
    .map(path => [path, sha(readFileSync(resolve(repo, path)))]);
  const revision = git('rev-parse', 'HEAD').toString().trim();
  const local = { diff: sha(diff), untracked };
  const changes = sha(JSON.stringify(local));
  const manifest: Record<string, string> = {};
  for (const file of readdirSync('dist-ui', { recursive: true, withFileTypes: true })) {
    if (!file.isFile()) continue;
    const path = resolve(file.parentPath, file.name);
    const key = path.slice(resolve('dist-ui').length).replaceAll('\\', '/');
    manifest[key] = sha(readFileSync(path));
  }
  const buildId = sha(JSON.stringify([revision, changes, mode, Object.entries(manifest).sort()]));
  return { buildId, mode, revision, changes, local, manifest };
}

export function validateWorker(manifest: Record<string, string>, worker: string, assets: { url: string; sha256: string }[]) {
  const path = new URL(worker).pathname;
  const js = readFileSync(resolve('dist-ui', '.' + path), 'utf8');
  const wasm = assets.find(resource => resource.url.endsWith('.wasm') && js.includes(new URL(resource.url).pathname.split('/').pop()!));
  const served = assets.find(resource => resource.url === worker);
  if (!served || !wasm || served.sha256 !== manifest[path] || wasm.sha256 !== manifest[new URL(wasm.url).pathname]) {
    throw new Error('Worker or linked WASM differs from the production manifest');
  }
  return { worker: served, wasm };
}
