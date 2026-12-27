// How a tab looks, for its row, for the card with its whole name and for the label at the mouse.
import { nameOf, panes } from '../panes.js'
import { tint } from '../projects/colours.js'
import { projectOf } from '../projects/projects.js'
import { state } from '../store.js'
import { words } from '../words.js'
import { ended } from './attention.js'
import { written } from './layout.js'
import { talkOf } from './same.js'
import { lookOf } from './states.js'

const t = words({
  en: { unsent: 'Not sent yet', unsaved: 'Not saved yet' },
  ko: { unsent: '아직 보내지 않음', unsaved: '아직 저장하지 않음' },
})

/**
 * { icon, tone, turns, project, title, name, whose, full, colour, tint, mark, news } of { at, unsaved }. `mark` says that something in it is
 * not sent or not saved. `news` is all that goes on in it, or ''. See panes.js for the names.
 */
export function faceOf({ at, unsaved }) {
  const kind = panes[at.pane]
  const card = state.cards[talkOf(at)]
  const look = card ? lookOf(card, ended[card.id]) : { icon: kind.iconOf?.(at) ?? kind.icon, tone: '' }
  const mark = unsaved ? t('unsaved') : written(at) ? t('unsent') : ''
  const colour = projectOf(at)?.colour ?? ''
  // The word is only worth its place when something goes on.
  return { ...look, ...nameOf(at), colour, tint: tint(colour), mark, news: [look.tone && look.word, mark].filter(Boolean).join(' · ') }
}
