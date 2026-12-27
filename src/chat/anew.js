import { open } from '../layout/layout.js'
import { draftOf } from '../pieces.js'

/** Takes a message into a new chat beside the one of this card, where a skill can get its tools. */
export function anew(draft, { folder, copy_of }) {
  const fresh = draftOf('new')
  fresh.text = [draft.text, fresh.text].filter((part) => part.trim()).join('\n\n')
  fresh.pieces.unshift(...draft.pieces)
  Object.assign(draft, { text: '', pieces: [] })
  open({ pane: 'new', folder: copy_of ?? folder })
}
