// What a shown page may say to the app. The picker (inside.js) shares its place with the scripts of the page, so every
// message can be a forgery. Only these shapes and sizes come through, and they are only ever shown as text.

/** Styles the picker reads. Also the ones a person can change by hand. */
export const STYLES = ['color', 'background-color', 'font-family', 'font-size', 'font-weight', 'line-height', 'padding', 'margin', 'gap', 'display', 'width', 'border', 'border-radius', 'box-shadow', 'fill', 'stroke']
/** More elements than this do not fit into one piece. */
export const MOST = 6

/** What a page can want and not have here. Each is a text in texts.js. */
const WISHES = ['says', 'asks', 'file']

/** Messages that a page may send in a second. A page that repeats an honest one with every picture stays far below. */
const FLOOD = 300

/** const full = counter(); full(time) is true for a message that is one too many. The time is in milliseconds. */
export function counter() {
  let start = -Infinity
  let count = 0
  return (time) => {
    if (time - start >= 1000) [start, count] = [time, 0]
    return ++count > FLOOD
  }
}

const text = (value, most) => (typeof value === 'string' ? value.replace(/\s+/g, ' ').trim().slice(0, most) : '')
const number = (value) => (Number.isFinite(value) ? Math.round(value) : 0)

const frame = (value) => ({ x: number(value?.x), y: number(value?.y), width: number(value?.width), height: number(value?.height) })
/** A place in a box, from 0 to 1. */
const part = (value) => (Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0)
const place = (value) => ({ x: part(value?.x), y: part(value?.y) })

/** A part of a selector finds something else, or nothing. */
const LONGEST = 400
const path = (value) => (typeof value === 'string' && value.length <= LONGEST ? text(value, LONGEST) : '')

function element(value) {
  if (!value || typeof value !== 'object') return null
  const styles = {}
  for (const name of STYLES) if (text(value.styles?.[name], 100)) styles[name] = text(value.styles[name], 100)
  return {
    /** Place of its tag in the source, see page.js. -1 if a script made it. */
    mark: Number.isInteger(value.mark) ? value.mark : -1,
    selector: path(value.selector),
    tag: text(value.tag, 120),
    text: text(value.text, 200),
    /** Only for finding it again, see again.js. */
    row: text(value.row, 200),
    others: Array.isArray(value.others) ? value.others.slice(0, 40).map((one) => text(one, 40)) : [],
    styles,
    box: frame(value.box),
  }
}

/** The message in a clean copy, or null. */
export function heard(data) {
  if (!data || typeof data !== 'object') return null
  if (data.loaded === true) return { loaded: true }
  if (data.left === true) return { left: true }
  if (data.stopped === true) return { stopped: true }
  if (data.focused === true) return { focused: true }
  if (data.drawn === true) return { drawn: true }
  if (data.alive === true) return { alive: true }
  if (WISHES.includes(data.note)) return { note: data.note, text: text(data.text, 300) }
  if (typeof data.problem === 'string') return { problem: text(data.problem, 300) }
  if (typeof data.link === 'string') return { link: text(data.link, 300) }
  if (Number.isFinite(data.wide)) return { wide: number(data.wide) }
  if (Number.isFinite(data.tall)) return { tall: number(data.tall) }
  // `lost` comes only after a search for what was picked before: how many are not there any more. `at` is the pressed place
  // in the last element, and `pin` the comment that is open, with the mark that its element has now.
  // `over` is how many elements were too many.
  const pin = typeof data.pin?.id === 'string' ? { id: text(data.pin.id, 40), at: place(data.pin.at), box: frame(data.pin.box), gone: data.pin.gone === true, mark: Number.isInteger(data.pin.mark) ? data.pin.mark : -1 } : null
  // The page has scrolled.
  if (Array.isArray(data.boxes)) return { boxes: data.boxes.slice(0, MOST).map(frame), pin }
  if (Array.isArray(data.picked)) {
    return { picked: data.picked.slice(0, MOST).map(element).filter(Boolean), over: number(data.over), at: place(data.at), pin, ...(Number.isInteger(data.lost) && { lost: data.lost }) }
  }
  return null
}
