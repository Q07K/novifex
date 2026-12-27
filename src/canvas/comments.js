// What the person and the chats do with the comments of a design. The comments are in the file. Their way to a chat and
// back is that of all comments, see ../comments/sent.js.
import { commentThreadNumbers, commentTimestamp, createCommentReply, deleteCommentThread, editCommentThread, replyToCommentThread, resolveCommentThread } from '@open-pencil/scene-graph/comments'
import { answered, numbered, reworded } from '../comments/rules.js'
import { chatFor as pickChat, collect as toBox, isTheirs, serveComments, withdraw } from '../comments/sent.js'
import { isIn } from '../layout/layout.js'
import { state } from '../store.js'
import { sessions } from './serve.js'
import { commentPiece, said, threadOn } from './threads.js'
import { t } from './words.js'

function edit(session, id, change, options) {
  const now = commentTimestamp()
  session.keepThreads(editCommentThread(session.threads, id, now, (thread) => change(thread, now)), options)
}

/** Returns the id of the new thread. Its pin is on `node`, and it is about all of `layers`. */
export function add(session, node, layers, at, text) {
  const thread = threadOn(session.editor.graph, node, { at, author: t('me'), text, now: commentTimestamp() })
  if (layers.length > 1) thread.layers = layers
  session.keepThreads([...session.threads, thread])
  return thread.id
}
export const reply = (session, id, text) => edit(session, id, (thread, now) => replyToCommentThread(thread, createCommentReply({ name: t('me') }, text, now)))
export function resolve(session, id, resolved) {
  edit(session, id, (thread, now) => resolveCommentThread(thread, resolved, now))
  if (resolved) withdraw(id)
}
export function remove(session, id) {
  edit(session, id, deleteCommentThread)
  withdraw(id)
}

/** Other agents than ours have no tools for the canvas. */
const canDraw = (card) => isTheirs(card) && !card.guest
/** The chat that a comment goes to: the one this design belongs to, or one in view that works in the same folder. */
export function chatFor(session, own) {
  // Its chat may work in a copy of the folder by now, where the design is another file.
  return pickChat(isIn(session.folder, state.cards[own]?.folder) ? own : '', session.folder, canDraw)
}

/** Puts these comments into the message box of the chat, or into that of a new one. */
export function collect(session, chat, ids) {
  // A change gives a new thread, so each is looked up when it is needed.
  const threadOf = (id) => session.threads.find((thread) => thread.id === id)
  const piece = (id) => (last) => numbered(commentPiece(session, threadOf(id), last), commentThreadNumbers(session.threads).get(id))
  return toBox(ids.map((id) => ({ id, last: said(threadOf(id)).at(-1).id, piece: piece(id) })), { home: 'canvas', key: session.key, chat, folder: session.folder })
}

serveComments('canvas', {
  has: (key) => Boolean(sessions.get(key)?.editor),
  // The file gets it with the next change, so that the chat can still take back what it did to the file.
  answer: (key, id, last, { model, text }) => edit(sessions.get(key), id, (thread, now) => ({ ...thread, replies: answered([thread, ...thread.replies], last, createCommentReply({ name: model, agent: model }, text, now)).slice(1) }), { later: true }),
  reword(key, id, last, old, text) {
    const session = sessions.get(key)
    const thread = session.threads.find((one) => one.id === id)
    // The file was read anew, and the comment is not in it any more.
    if (!thread) return last
    const before = said(thread)
    const now = reworded(before, last, old, text)
    const left = new Map(now.entries.map((one) => [one.id, one.text]))
    // The file keeps what was deleted, and says so.
    if (now.entries !== before) edit(session, id, (one) => ({ ...one, text: left.get(id), replies: one.replies.map((entry) => (left.has(entry.id) ? { ...entry, text: left.get(entry.id) } : { ...entry, deleted: true })) }))
    return now.last
  },
})
