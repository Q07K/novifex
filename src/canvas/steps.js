// Does what the model asks for, step by step. A step that fails is taken back alone, and the others stay.
import { paint, readColour, readNumber } from './values.js'

/** Names that small models use for the same things. */
const SAME = {
  action: 'do', op: 'do', kind: 'type', parent: 'in', into: 'in', content: 'text', characters: 'text', w: 'width', h: 'height',
  color: 'fill', colour: 'fill', background: 'fill', background_color: 'fill', border: 'stroke', border_color: 'stroke',
  border_width: 'stroke_width', stroke_weight: 'stroke_width', corner_radius: 'radius', border_radius: 'radius', direction: 'layout',
  create: 'add', insert: 'add', update: 'set', change: 'set', edit: 'set', remove: 'delete', rect: 'rectangle', box: 'frame',
  circle: 'ellipse', label: 'text', horizontal: 'row', vertical: 'column', hug: 'fit', auto: 'fit', '100%': 'fill',
  'space-between': 'between', left: 'start', top: 'start', right: 'end', bottom: 'end', 'flex-start': 'start', 'flex-end': 'end',
}
const KINDS = { frame: 'FRAME', text: 'TEXT', rectangle: 'RECTANGLE', ellipse: 'ELLIPSE' }
const LINES = { start: 'LEFT', center: 'CENTER', end: 'RIGHT' }
const LAYOUTS = { row: 'HORIZONTAL', column: 'VERTICAL', none: 'NONE' }
const NEW_LAYOUT = {
  itemSpacing: 0, paddingTop: 0, paddingRight: 0, paddingBottom: 0, paddingLeft: 0, primaryAxisAlign: 'MIN', counterAxisAlign: 'MIN',
}
const JUSTIFY = { start: 'MIN', center: 'CENTER', end: 'MAX', between: 'SPACE_BETWEEN' }
const ALIGN = { start: 'MIN', center: 'CENTER', end: 'MAX', stretch: 'STRETCH' }
const ARRANGED = ['gap', 'padding', 'justify', 'align']
const NOTHING = ['0', 'start', 'none', '']
const HOLDERS = ['FRAME', 'COMPONENT', 'SECTION', 'GROUP', 'CANVAS']
const LOOKS = [
  'name', 'text', 'x', 'y', 'width', 'height', 'fill', 'stroke', 'stroke_width', 'radius', 'opacity', 'font_size', 'font_weight',
  'layout', 'gap', 'padding', 'justify', 'align',
]
const KNOWN = ['do', 'type', 'id', 'in', 'index', ...LOOKS]
const FAR = 80

function pick(table, value, name) {
  const word = String(value).trim().toLowerCase()
  const found = table[word] ?? table[SAME[word]]
  if (!found) throw Error(`${name} must be ${Object.keys(table).join(', ')}, not ${JSON.stringify(value)}`)
  return found
}

function tidy(step) {
  const out = { unknown: [] }
  for (const [key, value] of Object.entries(step)) {
    if (value === null) continue
    const plain = key.replace(/([a-z])([A-Z])/g, '$1_$2').replaceAll('-', '_').toLowerCase()
    const name = KNOWN.includes(plain) ? plain : SAME[plain]
    if (KNOWN.includes(name)) out[name] ??= value
    else out.unknown.push(key)
  }
  return out
}

/** The width or height a step asks for: a number, "fill" (the frame) or "fit" (what is inside). */
function size(change, axis, value, node, parent, layout) {
  const word = typeof value === 'string' ? value.trim().toLowerCase() : value
  const wanted = ['fill', 'fit'].includes(word) ? word : SAME[word]
  const wide = axis === 'width'
  const inLayout = parent.layoutMode !== 'NONE' && parent.type !== 'CANVAS'
  const along = wide === (parent.layoutMode === 'HORIZONTAL')
  const own = layout === 'NONE' ? null : wide === (layout === 'HORIZONTAL') ? 'primaryAxisSizing' : 'counterAxisSizing'
  if (wanted === 'fill') {
    if (!inLayout) throw Error(`${axis} "fill" works only inside a frame with layout row or column`)
    Object.assign(change, along ? { layoutGrow: 1 } : { layoutAlignSelf: 'STRETCH' })
    if (own) change[own] = 'FIXED'
    if (node.type === 'TEXT' && wide) change.textAutoResize = 'HEIGHT'
    return
  }
  if (wanted === 'fit' && !own && node.type !== 'TEXT') throw Error(`${axis} "fit" works only for text and for frames with a layout`)
  const number = wanted === 'fit' ? null : readNumber(value, axis)
  if (number !== null && number < 1) throw Error(`${axis} must be at least 1`)
  if (inLayout) Object.assign(change, along ? { layoutGrow: 0 } : { layoutAlignSelf: parent.counterAxisAlign === 'STRETCH' ? 'MIN' : 'AUTO' })
  if (own) change[own] = number === null ? 'HUG' : 'FIXED'
  // Text is always as high as its lines, or it would run out of its box.
  if (node.type === 'TEXT') {
    if (wide) change.textAutoResize = number === null ? 'WIDTH_AND_HEIGHT' : 'HEIGHT'
    if (wide && number !== null) change.width = number
  } else if (number !== null) change[axis] = number
}

function paddings(value) {
  const all = typeof value === 'string' ? value.trim().split(/[\s,]+/) : [value].flat()
  const [top, right = top, bottom = top, left = right] = all.map((one) => Math.max(0, readNumber(one, 'padding')))
  return { paddingTop: top, paddingRight: right, paddingBottom: bottom, paddingLeft: left }
}

/** What a step changes on `node`. Throws before anything has changed. */
function changesOf(step, node, parent) {
  const change = {}
  const has = (key) => step[key] !== undefined
  const number = (key, least = 0) => {
    const value = readNumber(step[key], key)
    if (value < least) throw Error(`${key} must be at least ${least}`)
    return value
  }
  if (has('name')) change.name = String(step.name).trim() || node.name
  for (const key of ['text', 'font_size', 'font_weight']) {
    if (has(key) && node.type !== 'TEXT') throw Error(`${key} belongs to text layers. Add a text layer into this ${node.type.toLowerCase()} instead`)
  }
  if (has('text')) Object.assign(change, { text: String(step.text), styleRuns: [] })
  if (has('font_size')) change.fontSize = number('font_size', 1)
  if (has('font_weight')) change.fontWeight = step.font_weight === 'bold' ? 700 : Math.min(900, Math.max(100, Math.round(number('font_weight') / 100) * 100))
  if (has('x')) change.x = readNumber(step.x, 'x')
  if (has('y')) change.y = readNumber(step.y, 'y')
  if (has('fill')) {
    const colour = readColour(step.fill)
    change.fills = colour ? [paint(colour)] : []
  }
  if (has('stroke') || has('stroke_width')) {
    const colour = has('stroke') ? readColour(step.stroke) : undefined
    const before = node.strokes[0]
    const weight = has('stroke_width') ? number('stroke_width') : (before?.weight ?? 1)
    if (weight && colour === undefined && !before) throw Error('stroke_width needs a stroke colour too')
    if (colour === null || !weight) change.strokes = []
    else change.strokes = [{ align: 'INSIDE', ...before, ...(colour && paint(colour)), weight }]
  }
  if (has('radius')) Object.assign(change, { cornerRadius: number('radius'), independentCorners: false })
  if (has('opacity')) {
    const value = number('opacity')
    change.opacity = Math.min(1, value > 1 ? value / 100 : value)
  }
  if (has('align') && node.type === 'TEXT') {
    change.textAlignHorizontal = pick(LINES, step.align, 'align of text')
    step = { ...step, align: undefined }
  }
  const layout = has('layout') ? pick(LAYOUTS, step.layout, 'layout') : node.layoutMode
  if (layout !== 'NONE' && !['FRAME', 'COMPONENT', 'INSTANCE'].includes(node.type)) throw Error('only frames have a layout')
  // Some models fill in every field. A value that means "nothing" is no mistake then.
  if (layout === 'NONE') step = Object.fromEntries(Object.entries(step).filter(([key, value]) => !ARRANGED.includes(key) || !NOTHING.includes(String(value))))
  const arranged = ARRANGED.filter(has)
  if (arranged.length && layout === 'NONE') throw Error(`${arranged[0]} needs a layout. Set layout to row or column in the same step`)
  if (has('gap')) change.itemSpacing = number('gap')
  if (has('padding')) Object.assign(change, paddings(step.padding))
  if (has('justify')) change.primaryAxisAlign = pick(JUSTIFY, step.justify, 'justify')
  if (has('align')) change.counterAxisAlign = pick(ALIGN, step.align, 'align')
  for (const axis of ['width', 'height']) {
    if (has(axis)) size(change, axis, step[axis], node, parent, layout)
    // A frame that gets a layout keeps its size, as in CSS.
    else if (has('layout') && layout !== 'NONE' && node.layoutMode === 'NONE') size(change, axis, node[axis], node, parent, layout)
  }
  if (layout === node.layoutMode) return change
  // Not with their setLayoutMode: after it, saving a file that was opened loses the size of the frame.
  return { layoutMode: layout, ...(node.layoutMode === 'NONE' && NEW_LAYOUT), ...change }
}

/** The layer with this id, or the only one of the open page with this name. The page has an id too. */
export function layerOf(editor, wanted) {
  const { graph } = editor
  const name = String(wanted).trim()
  const node = graph.getNode(name)
  if (node && node.id !== graph.rootId) return node
  const same = []
  const walk = (ids) => ids.forEach((id) => {
    const one = graph.getNode(id)
    if (one.name === name) same.push(one)
    walk(one.childIds)
  })
  walk(graph.getNode(editor.state.currentPageId).childIds)
  if (same.length === 1) return same[0]
  if (same.length) throw Error(`${same.length} layers are called "${name}". Use one of these ids: ${same.slice(0, 5).map(({ id }) => id).join(', ')}`)
  throw Error(`there is no layer "${name}". canvas_look shows the ids`)
}

/**
 * Runs the steps on the open page and returns {worked, added: [id], touched: [id], failed: [{n, why}], notes: [text]}.
 * Steps with the same `order` in a row are one step for undo. Locks hold back the model, not the `person`.
 */
export function runSteps(editor, steps, order, { person = false } = {}) {
  const { graph } = editor
  const page = () => graph.getNode(editor.state.currentPageId)
  const made = new Map()
  const done = { worked: 0, added: [], touched: [], failed: [], notes: [] }

  function find(wanted, key) {
    if (wanted === undefined || wanted === '') throw Error(`"${key}" is missing: the id of a layer`)
    return layerOf(editor, made.get(String(wanted).trim()) ?? wanted)
  }

  function unlocked(node) {
    if (!person && graph.closest(node.id, (one) => one.locked)) throw Error(`the user has locked "${node.name}"`)
    return node
  }

  function layer(step) {
    const node = find(step.id ?? step.name, 'id')
    if (node.type === 'CANVAS') throw Error('this is the page, not a layer')
    return unlocked(node)
  }

  function holder(step) {
    const root = step.in === undefined || step.in === '' || /^(page|root|canvas)$/i.test(step.in)
    const node = root ? page() : find(step.in, 'in')
    if (!HOLDERS.includes(node.type)) throw Error(`"${node.name}" is a ${node.type.toLowerCase()} and cannot hold layers. Put it into a frame`)
    return unlocked(node)
  }

  /** Next to what is already on the page. */
  function free(parent) {
    if (parent.type !== 'CANVAS' || !parent.childIds.length) return { x: 0, y: 0 }
    const others = parent.childIds.map((id) => graph.getNode(id))
    return { x: Math.round(Math.max(...others.map(({ x, width }) => x + width)) + FAR), y: Math.min(...others.map(({ y }) => y)) }
  }

  function apply(node, step) {
    editor.updateNodeWithUndo(node.id, changesOf(step, node, graph.getNode(node.parentId)))
  }

  const verbs = {
    add(step) {
      const type = pick(KINDS, step.type ?? (step.text === undefined ? 'missing' : 'text'), 'type')
      const parent = holder(step)
      const place = free(parent)
      const [wide, high] = type === 'FRAME' ? [320, 240] : [100, 100]
      const id = editor.createShape(type, place.x, place.y, wide, high, parent.id, step.name === undefined ? undefined : String(step.name))
      const node = graph.getNode(id)
      const fits = type === 'TEXT' || (type === 'FRAME' && step.layout !== undefined && pick(LAYOUTS, step.layout, 'layout') !== 'NONE')
      apply(node, { ...(fits && { width: 'fit', height: 'fit' }), ...step })
      if (step.index !== undefined) editor.reorderChildWithUndo(id, parent.id, Math.max(0, readNumber(step.index, 'index')))
      done.added.push(id)
      if (step.name !== undefined) made.set(String(step.name).trim(), id)
    },
    set(step) {
      const node = layer(step)
      if (!LOOKS.some((key) => step[key] !== undefined)) throw Error(`nothing to set. Name one of ${LOOKS.join(', ')}`)
      apply(node, step)
      done.touched.push(node.id)
    },
    delete(step) {
      const { id } = layer(step)
      const before = [...editor.state.selectedIds]
      editor.select([id])
      editor.deleteSelected()
      editor.select(before.filter((other) => graph.getNode(other)))
      if (graph.getNode(id)) throw Error('this layer cannot be deleted')
    },
    move(step) {
      const node = layer(step)
      const parent = holder(step)
      if (graph.closest(parent.id, (one) => one.id === node.id)) throw Error('a layer cannot go into itself')
      editor.reorderChildWithUndo(node.id, parent.id, step.index === undefined ? parent.childIds.length : Math.max(0, readNumber(step.index, 'index')))
      if (node.parentId !== parent.id) throw Error(`"${node.name}" cannot go into "${parent.name}"`)
      const { x, y } = step
      if (x !== undefined || y !== undefined) apply(node, { x, y })
      done.touched.push(node.id)
    },
  }

  editor.recordEdit({ label: 'Chat', selection: 'keep', coalesceKey: order, ownStep: true }, () => {
    steps.forEach((raw, at) => {
      const n = at + 1
      try {
        const step = tidy(raw)
        const verb = verbs[step.do] ?? verbs[SAME[String(step.do).toLowerCase()]]
        if (!verb) throw Error(`"do" must be add, set, delete or move, not ${JSON.stringify(step.do)}`)
        const added = done.added.length
        try {
          editor.recordEdit({ label: 'Chat', selection: 'keep' }, () => verb(step))
        } catch (error) {
          done.added.length = added
          throw error
        }
        done.worked++
        if (step.unknown.length) done.notes.push(`Step ${n}: ${step.unknown.join(', ')} is not known here and was left out.`)
      } catch (error) {
        done.failed.push({ n, why: error.message })
      }
    })
  })
  done.added = done.added.filter((id) => graph.getNode(id))
  return done
}
