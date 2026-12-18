import { copyFileSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const web = join(here, '..');
const repo = join(web, '..');
const engine = join(repo, 'engine');

function copyData() {
  const from = join(repo, 'data', 'free');
  const to = join(web, 'public', 'data');
  mkdirSync(to, { recursive: true });
  for (const name of readdirSync(from)) {
    if (name.endsWith('.csv')) copyFileSync(join(from, name), join(to, name));
  }
  // The scenarios run on the full-scale world (data/fullscale) as public/data/fullscale, with its turns.json
  // (engine/fixtures/fullscale).
  const fullscale = join(repo, 'data', 'fullscale');
  const fullscaleTo = join(to, 'fullscale');
  mkdirSync(fullscaleTo, { recursive: true });
  for (const name of readdirSync(fullscale)) {
    if (name.endsWith('.csv')) copyFileSync(join(fullscale, name), join(fullscaleTo, name));
  }
  copyFileSync(join(engine, 'fixtures', 'fullscale', 'turns.json'), join(fullscaleTo, 'turns.json'));
  // Scenario files (data/scenarios/*.ron, format in its README) ship as public/data/scenarios.
  const scenarios = join(repo, 'data', 'scenarios');
  const scenariosTo = join(to, 'scenarios');
  mkdirSync(scenariosTo, { recursive: true });
  for (const name of readdirSync(scenarios)) {
    if (name.endsWith('.ron')) copyFileSync(join(scenarios, name), join(scenariosTo, name));
  }
}

copyData();

// Optional art/audio must never produce speculative runtime requests.
const assetRoot = join(web, 'public', 'assets');
function presentFiles(dir, prefix = '') {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = prefix + entry.name;
    if (entry.isDirectory()) return presentFiles(join(dir, entry.name), `${path}/`);
    return ['.gitkeep', 'README.md', 'present.json'].includes(entry.name) ? [] : [path];
  });
}
writeFileSync(join(assetRoot, 'present.json'), JSON.stringify(presentFiles(assetRoot).sort()));
