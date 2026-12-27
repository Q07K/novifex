// Shows the person something the model talks about, beside the chat. See `app_show` in engine/src/tools/panes.rs.
import { serveTools } from '../app-tools.js'
import { bringPage } from '../browser/pages.js'
import { pictureFrom, SHARP } from '../chat/pictures.js'
import { state } from '../store.js'
import { bringUp, terminalsOf } from '../terminal/serve.js'
import { isIn, layout, showFor } from './layout.js'

/** Says whether the person sees it now. */
function show({ what, path, line, folder }, chat) {
  if (what === 'changes') return showFor(chat, { pane: 'review', chat })
  if (what === 'file') {
    if (/\.fig$/i.test(path)) return showFor(chat, { pane: 'canvas', folder, path, chat })
    return showFor(chat, { pane: 'files', folder, path, line: line ?? 0, chat })
  }
  if (what === 'canvas') {
    const tab = layout.tabs.findLast(({ at }) => at.pane === 'canvas' && isIn(folder, at.folder || state.cards[at.chat]?.folder))
    if (!tab) throw Error('No canvas is open. Nothing is shown.')
    return showFor(chat, tab.at)
  }
  if (what === 'browser') return bringPage(chat)
  const last = terminalsOf(chat).findLast(({ number }) => number)
  if (!last) throw Error('No terminal is open. terminal_run opens one.')
  return bringUp(last.id, chat)
}

/** Hands a picture file to the model. The engine has read it, but only a browser opens every kind. */
async function look({ kind, base64 }) {
  const bytes = Uint8Array.from(atob(base64), (sign) => sign.charCodeAt(0))
  const bitmap = await createImageBitmap(new Blob([bytes], { type: kind })).catch(() => null)
  if (!bitmap) throw Error('This picture is broken or of a kind that cannot be opened.')
  const text = `${bitmap.width} x ${bitmap.height} pixels`
  bitmap.close()
  const { name } = await pictureFrom(new File([bytes], '', { type: kind }), SHARP)
  return { text, pictures: [name] }
}

serveTools('app_', {
  here: (chat) => layout.tabs.some(({ at }) => at.pane === 'chat' && at.chat === chat),
  async run(tool, values, chat) {
    if (tool === 'app_picture') return look(values)
    return show(values, chat) ? 'The user has it in front of them now, next to the chat.' : 'It is open in a tab next to the chat, behind what the user looks at now. Tell them the name of the tab.'
  },
})
