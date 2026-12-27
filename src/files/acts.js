// What can be done with a file or a folder of the tree, in one menu for every place that shows it.
import { SquarePlus, FolderOpen, MessageCirclePlus, SquareTerminal } from '../ui/icons.js'
import { isPicture, MOST, pictureFile, pictureFrom } from '../chat/pictures.js'
import { chatFor } from '../comments/sent.js'
import { inApp, openOutside } from '../host.js'
import { isSeen, open } from '../layout/layout.js'
import { addPiece, draftOf, piece, startDrag } from '../pieces.js'
import { attempt, notice } from '../store.js'
import { newTerminal } from '../terminal/open.js'
import { showFile } from './open.js'
import { t } from './texts.js'
import { fullPath, nameOf } from './tree.js'

/** The message box that things from this folder go to: that of a chat, or "new". */
export const boxFor = (chat, folder) => chatFor(chat, folder) || 'new'
export const showBox = (box, folder) => open(box === 'new' ? { pane: 'new', folder } : { pane: 'chat', chat: box }, { where: 'side' })

/** A whole file or folder. The model gets its path and can read it itself. */
const pathPiece = (path, isFolder) =>
  piece({ kind: 'file', title: nameOf(path), from: path, text: isFolder ? 'This is a folder of the project.' : 'This is a file of the project. Read it if you need what is in it.' })

/** With its `folder`, the message box can take the picture out of a file, too. */
export function dragPath(event, folder, path, isFolder) {
  startDrag(event, { ...pathPiece(path, isFolder), ...(isFolder ? {} : { folder }) })
  // For every other place that takes a text
  event.dataTransfer.setData('text/plain', path)
}

export async function toChat({ folder, path, isFolder, chat }) {
  const box = boxFor(chat, folder)
  addPiece(box, pathPiece(path, isFolder))
  if (!isSeen(box === 'new' ? { pane: 'new' } : { pane: 'chat', chat: box })) notice(t('added'), 'done', { act: { label: t('goChat'), run: () => showBox(box, folder) } })
  if (isFolder) return
  await attempt(async () => {
    const file = await pictureFile(folder, path)
    if (file && draftOf(box).pieces.filter(isPicture).length < MOST) addPiece(box, await pictureFrom(file))
  })
}

const copy = (text) => attempt(() => navigator.clipboard.writeText(text))

/** `it` is {folder, path, isFolder, chat}. */
export function actsOn(it) {
  const { folder, path, isFolder, chat } = it
  const full = fullPath(folder, path)
  return [
    ...(isFolder ? [] : [{ label: t('alone'), icon: SquarePlus, keys: 'Ctrl+Enter', run: () => openAlone(it) }]),
    { label: t('toChat'), icon: MessageCirclePlus, run: () => toChat(it) },
    ...(isFolder ? [{ label: t('terminal'), icon: SquareTerminal, run: () => newTerminal({ folder: full, chat }, { where: 'side' }) }] : []),
    ...(inApp ? [{ label: t('explorer'), icon: FolderOpen, run: () => attempt(() => openOutside(full)) }] : []),
    null,
    { label: t('copyPath'), run: () => copy(full) },
    { label: t('copyShort'), run: () => copy(path) },
  ]
}

export const openAlone = ({ folder, path, chat }) => showFile({ folder, path, chat, alone: true }, { where: 'here' })
