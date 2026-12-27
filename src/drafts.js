// Keeps what is written but not sent: on disk, so that it is there after a restart or a crash, and in every window.
import { watch } from 'vue'
import { ask, on } from './engine.js'
import { beforeClose } from './host.js'
import { panes } from './panes.js'
import { draftOf, drafts } from './pieces.js'
import { words } from './words.js'

const t = words({ en: { unsent: 'Message not sent: {title}' }, ko: { unsent: '보내지 않은 메시지: {title}' } })

const PAUSE = 500
/** What every window knows of each box: its draft as JSON, or '' if it is empty. */
const known = {}
/** Boxes whose newest draft is not on the disk yet. */
const left = new Set()
const windows = new BroadcastChannel('novifex-drafts')

const isEmpty = ({ text, pieces }) => !text.trim() && !pieces.length
const print = (draft) => (isEmpty(draft) ? '' : JSON.stringify({ text: draft.text, pieces: draft.pieces }))

function take(box, { text, pieces }) {
  if (typeof text !== 'string' || !Array.isArray(pieces)) return
  known[box] = print(Object.assign(draftOf(box), { text, pieces }))
}
windows.onmessage = ({ data: { box, json } }) => take(box, json ? JSON.parse(json) : { text: '', pieces: [] })

/** Reads the drafts of last time. */
export async function readDrafts() {
  const found = await ask('chat', 'drafts')
  // Another window may have told something newer in the meantime.
  for (const [box, draft] of Object.entries(found)) if (!(box in known)) take(box, draft)
}

async function write() {
  for (const box of left) {
    const json = known[box]
    // What fails stays in `left` for the next time. Closing the window tells about it.
    await ask('chat', 'keep', { name: box, draft: json ? JSON.parse(json) : null }).then(() => known[box] === json && left.delete(box), () => {})
  }
}

let timer
/** One after the other, so that an older draft can never replace a newer one. */
let work = Promise.resolve()
function flush() {
  clearTimeout(timer)
  timer = 0
  for (const [box, draft] of Object.entries(drafts)) {
    const json = print(draft)
    if (json === (known[box] ?? '')) continue
    known[box] = json
    left.add(box)
    windows.postMessage({ box, json })
  }
  return (work = work.then(write))
}

watch(drafts, () => {
  // A message that was sent must not come back after a crash.
  if (Object.keys(drafts).some((box) => known[box] && isEmpty(drafts[box]))) flush()
  else timer ||= setTimeout(flush, PAUSE)
}, { deep: true })
on('engine', ({ again }) => again && flush())
addEventListener('beforeunload', flush)

beforeClose.add(async () => {
  await flush()
  const titleOf = (box) => (box === 'new' ? panes.new.title() : panes.chat.title({ chat: box.replace('side-', '') }))
  return [...left].filter((box) => known[box]).map((box) => t('unsent', { title: titleOf(box) }))
})
