// The design in a few words, for the model.
import { colourOf, weigh } from './values.js'

const DEEPEST = 12
const round = (value) => Math.round(value * 10) / 10

function lengths(values) {
  return values.every((value) => value === values[0]) ? round(values[0]) : values.map(round).join(' ')
}

/** One layer in one line: 12:7 frame "Card" 0,0 320x200 column gap 8 fill #ffffff */
export function line(node, { full = false } = {}) {
  const out = [node.id, node.type.toLowerCase()]
  const text = node.type === 'TEXT' ? node.text.replaceAll('\n', '\\n') : ''
  if (node.name !== node.text) out.push(JSON.stringify(node.name))
  out.push(`${round(node.x)},${round(node.y)}`, `${round(node.width)}x${round(node.height)}`)
  if (node.type === 'TEXT') out.push(`text ${JSON.stringify(full || text.length <= 60 ? text : `${text.slice(0, 60)}…`)}`, `${round(node.fontSize)}px`)
  if (node.type === 'TEXT' && node.fontWeight !== 400) out.push(`weight ${node.fontWeight}`)
  if (node.layoutMode !== 'NONE') {
    out.push({ HORIZONTAL: 'row', VERTICAL: 'column' }[node.layoutMode] ?? 'grid')
    if (node.itemSpacing) out.push(`gap ${round(node.itemSpacing)}`)
    const padding = lengths([node.paddingTop, node.paddingRight, node.paddingBottom, node.paddingLeft])
    if (padding) out.push(`padding ${padding}`)
  }
  const [fill, stroke] = [colourOf(node.fills), colourOf(node.strokes)]
  if (fill !== 'none') out.push(`fill ${fill}`)
  if (stroke !== 'none') out.push(`stroke ${stroke} ${round(node.strokes[0].weight)}`)
  if (node.cornerRadius) out.push(`radius ${round(node.cornerRadius)}`)
  if (node.opacity < 1) out.push(`opacity ${round(node.opacity)}`)
  if (!node.visible) out.push('hidden')
  if (node.locked) out.push('locked')
  return out.join(' ')
}

function tree(graph, ids, depth, full, indent = '') {
  return ids.flatMap((id) => {
    const node = graph.getNode(id)
    const inside = node.childIds
    if (!inside.length || depth > 1) return [indent + line(node, { full }), ...tree(graph, inside, depth - 1, full, `${indent}  `)]
    return [`${indent}${line(node, { full })} (${inside.length} inside)`]
  })
}

/** Layers with everything in them, or as deep as `most` tokens allow. */
export function outline(graph, ids, { most = 1500, full = false } = {}) {
  let lines = []
  for (let depth = DEEPEST; depth > 0; depth--) {
    lines = tree(graph, ids, depth, full)
    if (weigh(lines.join('\n')) <= most) return lines.join('\n')
  }
  const kept = []
  let size = 0
  for (const next of lines) {
    size += weigh(next) + 1
    if (size > most - 20) break
    kept.push(next)
  }
  // Even one line can be too long, with a whole page of text in it.
  if (!kept.length) return `${lines[0].slice(0, most)}…`
  return `${kept.join('\n')}\n[${lines.length - kept.length} more layers]`
}
