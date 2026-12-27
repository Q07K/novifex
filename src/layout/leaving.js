// The window that dragged tabs are going to be, as it hangs at the mouse outside of this one. src-tauri/src/leaving.rs shows and moves
// it, and takes the page of the tab as it is on the screen. What stands above that page is not on any screen yet, so it is drawn here.
import { h, reactive, render } from 'vue'
import { hangs, leavingDo, leavingShow, leavingTake } from '../host.js'
import { PanelLeft, Plus, X } from '../ui/icons.js'
import { words } from '../words.js'
import { faceOf } from './face.js'
import { BAR, seen } from './layout.js'
import { GAP, LEAST, MOST, SHOWN, twoOf } from './row.js'
import { same } from './same.js'
import { roomOf } from './travel.js'
import { BUTTONS } from './window-marks.js'

const t = words({
  en: { one: 'Open in a new window', all: 'Open all in a new window' },
  ko: { one: '새 창에서 열기', all: '모두 새 창에서 열기' },
})

/** Whether the picture shows what goes on. If it cannot, the label at the mouse does. */
export const picture = reactive({ works: hangs })

// The sizes are those of Fold.vue, TabBar.vue, WindowButtons.vue and of the page in Layout.vue.
/** The colours of an icon, as in TabBar.vue. */
const TONES = { info: 'info', success: 'success', warning: 'warning-mark', danger: 'danger-mark' }
/** Where the first tab stands, and what the row needs behind the last one: the `+`, room to grab, and the buttons of the window. */
const FIRST = 40
const [PLUS, BEHIND] = [12, 12 + 24 + 24 + 144]
const [TOP, HIGH, ROUND, CORNER, FOOT] = [6, 28, 8, 13, 14.5]
/** The corners of the page belong to the row as well. */
const ROW = BAR + CORNER + 1

/** Where the tabs stand in a window that is so wide: [{ x, w }]. All share the room, but the shown one keeps a place for its `×`. */
export function placesIn(width, count, shown) {
  const room = width - FIRST - BEHIND - GAP * (count - 1)
  const even = Math.min(MOST, room / count)
  const own = Math.max(even, SHOWN)
  const others = Math.max(LEAST, Math.min(even, (room - own) / Math.max(count - 1, 1)))
  let x = FIRST
  return Array.from({ length: count }, (_, n) => {
    const w = n === shown ? own : others
    const place = { x, w }
    x += w + GAP
    return place
  })
}

/** The bar of ui/Pane.vue, with the line above it. */
const HEAD = 49
/** What stays in sight when a page gets another size, across and down: 0 is the beginning and 1 the end. */
const HOLDS = { chat: [0.5, 1], side: [0.5, 1], new: [0.5, 0.5], terminal: [0, 0], files: [0, 0], review: [0, 0] }

/** Something to ask for colours, and to draw icons in. */
function helper() {
  const box = document.createElement('div')
  box.style.display = 'none'
  document.body.append(box)
  return {
    colour(value, tint = {}) {
      box.removeAttribute('style')
      box.style.display = 'none'
      for (const [name, one] of Object.entries(tint)) box.style.setProperty(name, one)
      box.style.color = value
      return getComputedStyle(box).color
    },
    svg(icon) {
      render(h(icon, { size: 16 }), box)
      const { outerHTML } = box.querySelector('svg')
      render(null, box)
      return outerHTML
    },
    end: () => box.remove(),
  }
}

const canvas = (width, height) => Object.assign(document.createElement('canvas'), { width, height }).getContext('2d')
/** Three numbers from 0 to 255, whatever way the colour is written. */
function numbers(colour) {
  const pen = canvas(1, 1)
  pen.fillStyle = colour
  pen.fillRect(0, 0, 1, 1)
  return [...pen.getImageData(0, 0, 1, 1).data].slice(0, 3)
}

async function stamp(pen, svg, x, y, colour) {
  const image = new Image(16, 16)
  image.src = `data:image/svg+xml,${encodeURIComponent(svg.replaceAll('currentColor', colour))}`
  await image.decode()
  pen.drawImage(image, x, y, 16, 16)
}

/** Writes as much of a text as there is room for, and says how wide that is. */
function write(pen, text, x, width) {
  let shown = text
  if (pen.measureText(text).width > width) {
    const letters = [...text]
    while (letters.length && pen.measureText(`${letters.join('')}…`).width > width) letters.pop()
    shown = `${letters.join('')}…`
  }
  pen.fillText(shown, x, TOP + HIGH / 2)
  return pen.measureText(shown).width
}

/** The upper end of a window of `width` pixels with these tabs, `shown` is the number of the one in front. */
async function drawRow(help, faces, shown, width, scale, across) {
  const pen = canvas(across, Math.round(ROW * scale))
  pen.scale(scale, scale)
  const [surface, page, line, text, muted] = ['surface', 'canvas', 'border', 'text', 'text-muted'].map((name) => help.colour(`var(--color-${name})`))
  const font = getComputedStyle(document.body).fontFamily
  pen.textBaseline = 'middle'
  pen.lineWidth = 1

  // The ground, and the round corners of the page. Its sides lie outside of the window.
  pen.fillStyle = surface
  pen.fillRect(0, 0, width, BAR)
  for (const x of [0, width - CORNER]) pen.fillRect(x, BAR, CORNER, CORNER + 1)
  const edge = new Path2D()
  edge.moveTo(-0.5, ROW)
  edge.arcTo(-0.5, BAR + 0.5, width / 2, BAR + 0.5, CORNER)
  edge.arcTo(width + 0.5, BAR + 0.5, width + 0.5, ROW, CORNER)
  edge.lineTo(width + 0.5, ROW)
  pen.fillStyle = page
  pen.save()
  pen.beginPath()
  pen.rect(0, BAR, width, 2)
  for (const x of [0, width - CORNER]) pen.rect(x, BAR, CORNER, CORNER + 1)
  pen.clip()
  pen.fill(edge)
  pen.restore()
  pen.strokeStyle = line
  pen.stroke(edge)

  // The button for the list.
  const button = new Path2D()
  button.roundRect(6.5, 6.5, 27, 27, 7.5)
  pen.fillStyle = page
  pen.fill(button)
  pen.stroke(button)
  await stamp(pen, help.svg(PanelLeft), 12, 12, text)

  const places = placesIn(width, faces.length, shown)
  for (const [n, face] of faces.entries()) {
    const { x, w } = places[n]
    const [on, many] = [n === shown, faces.length > 1]
    const own = (name) => help.colour(`var(--tint${name})`, face.tint)
    pen.fillStyle = own(on || !many ? '' : '-chosen')
    if (on) {
      // It is one with the page below, and widens where the two meet.
      const shape = new Path2D()
      const foot = BAR + 0.5
      shape.moveTo(x - 14, foot)
      shape.arc(x - 14, foot - FOOT, FOOT, Math.PI / 2, 0, true)
      shape.arcTo(x + 0.5, TOP + 0.5, x + w / 2, TOP + 0.5, ROUND - 0.5)
      shape.arcTo(x + w - 0.5, TOP + 0.5, x + w - 0.5, foot, ROUND - 0.5)
      shape.arc(x + w + 14, foot - FOOT, FOOT, Math.PI, Math.PI / 2, true)
      pen.fill(shape)
      pen.fillRect(x - 12, BAR, w + 24, 2)
      pen.stroke(shape)
    } else {
      const shape = new Path2D()
      shape.roundRect(x, TOP, w, HIGH, ROUND)
      pen.fill(shape)
    }
    const ink = own('-ink')
    const strong = on || many ? text : muted
    if (w >= SHOWN) await stamp(pen, help.svg(face.icon), x + 8, 12, face.tone ? help.colour(`var(--color-${TONES[face.tone]})`) : ink)
    const shut = on || w > 132
    if (shut && w >= SHOWN) await stamp(pen, help.svg(X), x + w - 22, 12, strong)
    pen.font = `${many ? 600 : 400} 14px ${font}`
    pen.fillStyle = strong
    let from = x + 32
    const until = x + w - (w > 132 ? 32 : shut ? 28 : 8)
    if (w < 100) {
      if (w >= SHOWN || !on) write(pen, twoOf(face.title), w >= SHOWN ? from : x + 30, w)
      continue
    }
    if (face.project && w > 168) {
      pen.fillStyle = ink
      from += write(pen, face.project, from, Math.max((until - from) * 0.4, 40))
      from += write(pen, ' / ', from, 40)
      pen.fillStyle = strong
    }
    write(pen, face.title, from, until - from)
  }

  const { x, w } = places.at(-1)
  await stamp(pen, help.svg(Plus), x + w + PLUS + 4, 12, text)
  for (const [n, { path }] of BUTTONS.entries()) {
    pen.save()
    pen.translate(width - 48 * (BUTTONS.length - n) + 19, 15)
    pen.strokeStyle = text
    pen.stroke(new Path2D(path))
    pen.restore()
  }
  return pen
}

/** What letting go does. It is not made smaller with the rest. */
function drawSign(help, text, scale) {
  const font = `500 14px ${getComputedStyle(document.body).fontFamily}`
  const measure = canvas(1, 1)
  measure.font = font
  const width = Math.ceil(measure.measureText(text).width) + 24
  const pen = canvas(Math.round(width * scale), Math.round(32 * scale))
  pen.scale(scale, scale)
  pen.fillStyle = help.colour('var(--color-accent)')
  pen.beginPath()
  pen.roundRect(0, 0, width, 32, 8)
  pen.fill()
  Object.assign(pen, { font, textBaseline: 'middle', fillStyle: help.colour('var(--color-on-accent)') })
  pen.fillText(text, 12, 16)
  return pen
}

/** In milliseconds: how long a tab that came to the front needs at least, how long it must rest then, and when we stop waiting for it. */
const [SETTLES, RESTS, LATEST] = [150, 50, 500]

/** A tab that has never been seen loads what it shows, and draws it in several steps. `came` is when it came to the front. */
async function settled(id, came) {
  let changed = came
  const age = () => performance.now() - came
  const watcher = new MutationObserver(() => (changed = performance.now()))
  const view = document.getElementById(`view-${id}`)
  if (view) watcher.observe(view, { childList: true, subtree: true, attributes: true, characterData: true })
  while (age() < SETTLES || (age() < LATEST && performance.now() - changed < RESTS)) await new Promise((done) => setTimeout(done, 16))
  watcher.disconnect()
}

async function show(all, shown, id) {
  const scale = devicePixelRatio
  const room = roomOf(id)
  const px = (value) => Math.round(value * scale)
  const [width, height] = [px(room.w), px(room.h)]
  const box = seen.value.get(id)
  const area = document.getElementById('panes').getBoundingClientRect()
  const help = helper()
  try {
    const row = await drawRow(help, all.map((at) => faceOf({ at })), shown, width / scale, scale, width)
    const sign = drawSign(help, t(all.length > 1 ? 'all' : 'one'), scale)
    const colour = (name) => numbers(help.colour(`var(--color-${name})`))
    const about = new TextEncoder().encode(JSON.stringify({
      width,
      height,
      room: [width / scale, height / scale],
      row: row.canvas.height,
      sign: [sign.canvas.width, sign.canvas.height],
      pane: box ? { x: px(area.x + box.x), y: px(area.y + box.y + BAR), width: px(box.w), height: px(box.h - BAR) } : null,
      head: px(HEAD),
      hold: HOLDS[all[shown].pane] ?? [0.5, 0],
      bar: px(BAR),
      ground: colour('canvas'),
      edge: colour('accent'),
      line: colour('border'),
      still: matchMedia('(prefers-reduced-motion: reduce)').matches,
    }))
    const parts = [about, ...[row, sign].map((pen) => pen.getImageData(0, 0, pen.canvas.width, pen.canvas.height).data)]
    const bytes = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 4))
    new DataView(bytes.buffer).setUint32(0, about.length, true)
    parts.reduce((at, part) => (bytes.set(part, at), at + part.length), 4)
    await leavingShow(bytes)
  } finally {
    help.end()
  }
}

/**
 * Begins when `all` begin to move, with number `shown` in front, and takes a picture of this window. `id` is the tab of that one, if there
 * is one, and `came` says when it came to the front. Nothing else may show before `taken`, or it would be in the picture.
 * `show` hangs the new window at the mouse. It can go `away` for a while and `grow` to its place. It must `end` in every case.
 */
export function leave(all, shown, id, came) {
  // Two that show the same are one in the new window.
  const each = all.filter((at, n) => all.findIndex((one) => same(one, at)) === n)
  const first = each.findIndex((one) => same(one, all[shown]))
  let told = (async () => {
    if (id) await settled(id, came)
    await leavingTake()
  })()
  // The label is as good, only not outside of the window.
  const lost = (why) => {
    picture.works = false
    console.warn('The tabs do not show outside of the window:', why)
    return false
  }
  told = told.then(() => true, lost)
  const taken = told
  const tell = (what) => (told = told.then((there) => there && what().then(() => true, lost)))
  let [begun, hidden] = [false, false]
  return {
    taken,
    show() {
      if (!begun) tell(() => show(each, first, id))
      begun = true
    },
    away(is) {
      if (begun && is !== hidden) tell(() => leavingDo({ away: is }))
      if (begun) hidden = is
    },
    grow: (place) => tell(() => leavingDo({ grow: place })),
    end: () => tell(() => leavingDo('end')),
  }
}
