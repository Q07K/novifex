// What is open next to a chat in this window, for the list that a message brings along. See chat/beside.js.
import { openPages } from '../browser/pages.js'
import { state } from '../store.js'
import { isModels, terminalsOf } from '../terminal/serve.js'
import { isBeside, isIn, isSeen, layout } from './layout.js'

/** `chat` is "" for one that begins now in `folder`. */
export function aroundOf(chat, folder) {
  const belongs = (at) => isIn(folder, at.folder || state.cards[at.chat]?.folder) || isBeside(at, chat)
  const homeOf = (at) => at.folder || state.cards[at.chat]?.folder || folder
  const tabs = (pane) => layout.tabs.filter(({ at }) => at.pane === pane && belongs(at)).map(({ at }) => ({ at, path: at.path, seen: isSeen(at) }))
  /** From the folder of the chat, or the whole path for a file of another project. */
  const pathOf = ({ at }) => (isIn(folder, homeOf(at)) || /^([a-z]:|[\\/])/i.test(at.path) ? at.path : `${homeOf(at).replace(/[\\/]+$/, '')}/${at.path}`)
  const review = chat && layout.tabs.find(({ at }) => at.pane === 'review' && at.chat === chat)
  return {
    pages: openPages(chat),
    // Also an empty one, or one that was not in front since the app began: the person has opened it to use it from here.
    browser: layout.tabs.some(({ at }) => at.pane === 'browser' && isBeside(at, chat)),
    terminals: terminalsOf(chat, folder).filter(({ number }) => number).map((one) => ({ number: one.number, name: one.live?.name ?? 'a shell', own: isModels(chat, one), seen: one.seen })),
    files: tabs('files').filter(({ path }) => path).map((one) => ({ path: pathOf(one), seen: one.seen })),
    // The tools for the canvas only reach designs of the chat's own folder.
    canvases: tabs('canvas').filter(({ at }) => isIn(folder, homeOf(at))).map(({ path, seen }) => ({ path, seen })),
    changes: review ? { seen: isSeen(review.at) } : null,
  }
}

/** The tools for what is open there. */
export const toolsFor = ({ pages, terminals, browser }) => [...(pages.length || browser ? ['browser'] : []), ...(terminals.length ? ['panes'] : [])]
