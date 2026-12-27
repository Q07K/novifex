// Comments on the layers of a design, as OpenPencil keeps them in the file. Only rules, so that they can be tested without
// a screen: which layer a comment is on, and where its pin stands.
import { createSceneGeometry, screenToWorld, worldRectToScreen, worldToScreen } from '@open-pencil/core/geometry'
import { commentPosition, createCommentThread, liveReplies, readComments } from '@open-pencil/scene-graph/comments'
import { isPluginDataEntry, OPEN_PENCIL_PLUGIN_DATA } from '@open-pencil/scene-graph/plugin-data'
import { unanswered } from '../comments/rules.js'
import { piece } from '../pieces.js'
import { layerPiece } from './piece.js'

/** Theirs would stay on the outermost layer. This one is on the very layer that the person has pressed. */
export function threadOn(graph, node, { at, author, text, now }) {
  const { x, y } = graph.getAbsolutePosition(node.id)
  const pageId = graph.pageOf(node.id)
  return { ...createCommentThread(graph, { pageId, at, author: { name: author }, text, now }), nodeId: node.id, nodeName: node.name, offsetX: at.x - x, offsetY: at.y - y }
}

/** The layer of a comment, or null once it is gone. A comment never moves on to another layer. */
export const layerIn = (graph, thread) => graph.getNode(thread.nodeId ?? '') ?? null
/** All layers of a comment that are still there. One on several has their ids as its `layers`, and its pin is on the last. */
export const layersOf = (graph, { nodeId, layers = [nodeId ?? ''] }) => layers.map((id) => graph.getNode(id)).filter(Boolean)

/** The comments of a design. OpenPencil writes `layers` into the file with the rest, but leaves it out when it reads. */
export function threadsIn(graph) {
  const stored = graph.getNode(graph.rootId)?.pluginData?.find((entry) => isPluginDataEntry(entry, OPEN_PENCIL_PLUGIN_DATA.comments))
  const threads = readComments(graph)
  const all = threads.length ? JSON.parse(stored.value) : []
  return threads.map((thread) => {
    const layers = all.find((one) => one?.id === thread.id)?.layers
    return Array.isArray(layers) && layers.length && layers.every((id) => typeof id === 'string') ? { ...thread, layers } : thread
  })
}

/** The box of a layer on the screen, counted from the corner of the drawing. */
export function boxOf({ graph, state }, id) {
  return worldRectToScreen(state, createSceneGeometry(graph, state.rotationPreview).bounds(graph.getNode(id)))
}

/** Where the pin stands on the screen. It stays on its layer, also when that got smaller. */
export function pinOf({ graph, state }, thread) {
  const { x, y } = worldToScreen(state, commentPosition(graph, thread))
  if (!layerIn(graph, thread)) return { x, y }
  const box = boxOf({ graph, state }, thread.nodeId)
  const inside = (value, from, length) => Math.min(Math.max(value, from), from + length)
  return { x: inside(x, box.x, box.width), y: inside(y, box.y, box.height) }
}

/** The innermost layer at a place of the screen. Frames without a colour are only found by the way of a usual click. */
export function layerAt(editor, place) {
  const { x, y } = screenToWorld(editor.state, place)
  return editor.hitTestAtPoint(x, y, true) ?? editor.hitTestAtPoint(x, y)
}

/** The comment and its answers. */
export const said = (thread) => [thread, ...liveReplies(thread)]

/** The comment as a part of a message. */
export function commentPiece(session, thread, last) {
  const { graph } = session.editor
  const note = unanswered(said(thread), last).map(({ text }) => text).join('\n')
  const layers = layersOf(graph, thread)
  if (layers.length) return layerPiece(session, layers.map(({ id }) => id), note)
  return piece({ kind: 'layer', title: thread.nodeName ?? '', from: session.path, text: 'This layer was deleted. The comment is older than that.', note })
}
