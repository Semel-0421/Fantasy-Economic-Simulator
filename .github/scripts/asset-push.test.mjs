import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { assetPaths, isAsset, validateAssets } from './asset-push.mjs';

const image = 'Docs/assets/npc/gallery/elf/01.png';

test('only media and isolated asset companions qualify', () => {
  for (const name of [image, 'web/public/icons/a.png', 'web/public/assets/ui/a.webp',
    'Assets/Art/model.fbx.meta', 'Docs/assets/evidence/badge/prompt.txt',
    ...['index.html', 'roster.js', 'mapping.csv', 'REPORT.ko.md', 'generation.json']
      .map(file => 'Docs/assets/npc/gallery/' + file)]) {
    assert.ok(isAsset(name), name);
  }
  for (const name of ['web/src/assets/manifest.json', 'web/tests/ref.png', 'web/public/assets/foo.js',
    '.github/workflows/web.yml', 'Assets/_Game/foo.cs', 'Assets/StreamingAssets/Data/items.csv',
    'Docs/assets/run.js', 'Docs/assets/viewer/package.json', 'Docs/assets/a.png.sh', 'engine/a.rs',
    'Docs/assets/index.html', 'Docs/assets/balance.csv', 'Docs/assets/npc/gallery/game-data.csv',
    'Docs/assets/notes/REPORT.md', 'Docs/assets/npc/gallery/other.md', 'Docs/assets/tool/roster.js']) {
    assert.ok(!isAsset(name), name);
  }
});

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), 'asset-ci-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim();
  const write = (path, data) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), data);
  };
  const commit = () => {
    git('add', '--', '.');
    git('-c', 'user.name=Test', '-c', 'user.email=test@example.invalid', 'commit', '-qm', 'fixture');
    return git('rev-parse', 'HEAD');
  };
  git('init', '-q');
  write('engine/game.rs', 'original');
  const before = commit();
  git('update-ref', 'refs/remotes/origin/rust-port', before);
  const paths = (start = before) => assetPaths(root, start, git('rev-parse', 'HEAD'), 'rust-port');
  return { root, git, write, commit, paths };
}

test('existing and new branches use a verified base, including deletes', t => {
  const { root, git, write, commit, paths } = fixture(t);
  assert.equal(paths(), null);
  write(image, 'example');
  const first = commit();
  assert.deepEqual(paths(), [image]);
  assert.deepEqual(paths('0'.repeat(40)), [image]);
  assert.equal(paths('a'.repeat(40)), null);
  write('Docs/assets/npc/gallery/mapping.csv', 'name,position');
  const second = commit();
  assert.deepEqual(paths().sort(), [image, 'Docs/assets/npc/gallery/mapping.csv']);
  git('rm', image);
  commit();
  assert.deepEqual(paths(second), [image]);
  assert.equal(assetPaths(root, first, second, 'rust-port'), null);
  git('update-ref', '-d', 'refs/remotes/origin/rust-port');
  assert.equal(paths('0'.repeat(40)), null);
});

test('a reverted code change or a move from code to assets keeps the full gate', t => {
  const { git, write, commit, paths } = fixture(t);
  write('engine/game.rs', 'edited');
  commit();
  write('engine/game.rs', 'original');
  write(image, 'example');
  const base = commit();
  assert.equal(paths(), null);
  git('mv', 'engine/game.rs', 'Docs/assets/npc/gallery/old.txt');
  commit();
  assert.equal(paths(base), null);
});

test('a mixed push beyond 300 paths still runs the full gate', t => {
  const { write, commit, paths } = fixture(t);
  for (let i = 0; i < 305; i++) write('Docs/assets/' + i + '.png', 'example');
  write('web/src/app.ts', 'code');
  commit();
  assert.equal(paths(), null);
});

test('invalid or unresolved assets cannot pass validation', t => {
  const { root, write } = fixture(t);
  write('Docs/assets/npc/gallery/roster.js', 'runArbitraryCode()');
  assert.throws(() => validateAssets(root, ['Docs/assets/npc/gallery/roster.js']));
  for (const data of ['', 'version https://git-lfs.github.com/spec/v1\n', 'broken', Buffer.alloc(5_000_001)]) {
    write(image, data);
    assert.throws(() => validateAssets(root, [image]));
  }
  write('Docs/assets/npc/gallery/mapping.json', '{');
  assert.throws(() => validateAssets(root, ['Docs/assets/npc/gallery/mapping.json']));
});
