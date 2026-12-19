import { t } from '../i18n';
import { MANIFEST } from '../assets/manifest';
import { textures } from '../assets/loader';
import { el } from './dom';

function illustration(): Element {
  if (textures.has('loading-key')) {
    const img = el('img', { className: 'loading-art' });
    img.src = `assets/${MANIFEST['loading-key']!.path}`;
    img.alt = '';
    img.width = 960;
    img.height = 540;
    return img;
  }
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 960 540');
  svg.setAttribute('class', 'loading-art');
  svg.setAttribute('aria-hidden', 'true');
  for (const [d, fill] of [
    ['M0 0H960V540H0Z', 'var(--parchment-dark)'],
    ['M0 280L160 120L360 310L620 100L960 320V540H0Z', 'var(--sage)'],
    ['M0 420L230 260L540 400L820 240L960 350V540H0Z', 'var(--forest)'],
    ['M360 540L520 360H590L540 390L520 540Z', 'var(--parchment)'],
    ['M510 360V250H550V210H580V250H620V360ZM490 280L565 190L640 280Z', 'var(--wood)'],
    ['M550 360V315H580V360Z', 'var(--wood-dark)'],
  ]) {
    const path = document.createElementNS(svg.namespaceURI, 'path');
    path.setAttribute('d', d!);
    path.setAttribute('fill', fill!);
    svg.append(path);
  }
  return svg;
}

/** The engine does not report weeks while it builds the world, so the progress stays indeterminate. */
export function loadingScreen(root: HTMLElement): () => void {
  const tips = ['loading.tip-1', 'loading.tip-2', 'loading.tip-3', 'loading.tip-4', 'loading.tip-5', 'loading.tip-6'] as const;
  const tip = el('p', { id: 'loading-tip', text: t('loading.tip-1') });
  const progress = el('progress');
  progress.setAttribute('aria-label', t('loading.title'));
  const status = el('p', { id: 'status', text: t('loading.detail') });
  status.setAttribute('role', 'status');
  const node = el('main', { id: 'loading-screen', className: 'loading-screen' },
    el('h1', { text: t('loading.title') }), illustration(), status, progress, tip,
  );
  node.setAttribute('aria-busy', 'true');
  root.replaceChildren(node);
  let index = 0;
  const timer = window.setInterval(() => {
    index = (index + 1) % tips.length;
    tip.textContent = t(tips[index]!);
  }, 5000);
  return () => window.clearInterval(timer);
}
