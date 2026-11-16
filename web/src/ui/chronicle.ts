import { language, t } from '../i18n';
import type { Views } from '../sim/types';
import { MANIFEST, displaySize } from '../assets/manifest';
import { textures } from '../assets/loader';
import { el } from './dom';

type Event = Views['chronicle'][number];
const kinds = {
  CropFailure: 'crop-failure', WorkedOutMine: 'worked-out-mine', NewRoad: 'new-road', Boom: 'boom',
} as const;
const unit = (value: number, name: 'year' | 'week'): string => new Intl.NumberFormat(language.locale, {
  style: 'unit', unit: name, unitDisplay: 'long', numberingSystem: 'latn',
}).format(value);

/** Ages stay anchored to the saved arrival, even after playing more weeks. */
export function chronicleLine(event: Event, arrival: number, place: (node: number) => string): string {
  const age = Math.max(0, arrival - event.turn);
  const years = Math.floor(age / 52), weeks = age % 52;
  const time = years === 0 ? unit(weeks, 'week') : weeks === 0 ? unit(years, 'year')
    : t('chronicle.duration', { years: unit(years, 'year'), weeks: unit(weeks, 'week') });
  return t('chronicle.row', {
    place: place(event.place), when: t('chronicle.before-arrival', { time }), event: t(`chronicle.${kinds[event.kind]}`),
  });
}

function eventIcon(event: Event): HTMLElement {
  const kind = kinds[event.kind], id = `history-${kind}`;
  if (textures.has(id)) {
    const img = el('img', { className: 'history-icon good-icon' });
    img.src = `assets/${MANIFEST[id]!.path}`;
    img.alt = '';
    Object.assign(img, displaySize(id));
    return img;
  }
  const chip = el('span', { className: 'history-icon good-icon good-chip' });
  chip.dataset.initial = { CropFailure: 'C', WorkedOutMine: 'M', NewRoad: 'R', Boom: 'B' }[event.kind];
  chip.dataset.kind = event.kind;
  chip.setAttribute('aria-hidden', 'true');
  return chip;
}

/** Lives above the weekly log, also reachable through More on a phone. */
export function chroniclePanel(events: Views['chronicle'], arrival: number, place: (node: number) => string): HTMLElement {
  const panel = el('details', { id: 'chronicle', className: 'card' },
    el('summary', { text: t('chronicle.title') }),
    events.length ? el('ul', { className: 'rows' }, ...events.map((event) => el('li', {},
      eventIcon(event), el('span', { text: chronicleLine(event, arrival, place) }),
    ))) : el('p', { className: 'note', text: t('chronicle.empty') }),
  );
  panel.open = true;
  return panel;
}
