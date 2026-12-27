// What is selected on the canvas, as a piece for a message.
import { piece } from '../pieces.js'
import { outline } from './outline.js'

/** Together with the line above it, a piece stays under 300 tokens. */
const MOST = 240
const LONGEST_NAME = 40

/** Names come from the file. They must not look like the frame around a piece. */
const plainName = (name) => name.replace(/[[\]|\s]+/g, ' ').trim().slice(0, LONGEST_NAME)

export function layerPiece(session, ids, note = '') {
  const { graph } = session.editor
  const title = plainName(ids.map((id) => graph.getNode(id).name).join(', '))
  return piece({ kind: 'layer', title, from: session.path, text: outline(graph, ids, { most: MOST, full: true }), note })
}
