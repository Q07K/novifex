// Which things need only one tab. Nothing here knows the screen, so it can be tested without one.

/**
 * Windows takes `\` for `/` and does not tell `a` from `A`. Elsewhere these are names of their own, and only there does a
 * path begin with one `/`. The engine sees it like this, too: see `one_name` in src-tauri/engine/src/exec/files.rs.
 */
const isWindows = (path) => !/^\/(?!\/)/.test(path)

/** The path of a file in `folder`, with `/` between the names. */
export const tidyPath = (path, folder = path) => (isWindows(folder) ? String(path).replaceAll('\\', '/') : String(path)).replace(/^(\.\/)+/, '')
const root = (folder) => tidyPath(folder).replace(/\/+$/, '') + '/'
/** The same for all paths that lead to one place. */
const plain = (path, folder) => (isWindows(folder) ? path.toLowerCase() : path)

/** The path of a file as seen from the folder. A model may have written all of it. */
export function within(folder, path) {
  const file = tidyPath(path, folder || path)
  return plain(file, folder).startsWith(plain(root(folder), folder)) ? file.slice(root(folder).length) : file
}

/** One file has one key, however its folder is written. */
export const keyOf = (folder, path) => plain(root(folder) + within(folder, path), folder || path)

const file = ({ folder = '', path = '' }) => keyOf(folder, path)
const chat = (at) => at.chat
/** The files of a folder have one tab. A file that was opened alone has its own. */
const files = (at) => (at.alone ? `alone ${file(at)}` : keyOf(at.folder ?? '', ''))
/** What says which tab it is. The rest of `at` says what it shows at the moment. Of other panes, all of it counts. */
const KEYS = { chat, review: chat, artifacts: chat, new: () => '', settings: () => '', canvas: file, preview: file, files, terminal: ({ id }) => id, side: chat, context: chat }

/** The chat whose messages a tab shows, or ''. Questions on the side have one of their own, once the first is asked. */
export const talkOf = ({ pane, chat, side }) => ({ chat, side })[pane] ?? ''

/** The name of the message box in a tab, see `drafts` in pieces.js, or ''. */
export const boxOf = ({ pane, chat }) => ({ chat, side: `side-${chat}`, new: 'new' })[pane] ?? ''

export function same(a, b) {
  if (a.pane !== b.pane) return false
  const key = KEYS[a.pane] ?? JSON.stringify
  return key(a) === key(b)
}
