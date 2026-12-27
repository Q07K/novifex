// What the model does on the canvas. The engine has already checked the path and asked the person.
import { ask } from '../engine.js'
import { open } from '../layout/layout.js'
import { state } from '../store.js'
import { line, outline } from './outline.js'
import { meant, orderOf } from './serve.js'
import { openFile } from './session.js'
import { layerOf, runSteps } from './steps.js'

const LONGEST_CODE = 16_000
const wait = (ms) => new Promise((done) => setTimeout(done, ms))

async function until(check, ms) {
  for (const end = Date.now() + ms; !check() && Date.now() < end; ) await wait(50)
}

async function design(args, chat, { make = false } = {}) {
  let session = meant(args)
  if (!session && !args.path) throw Error('No design is open. Name its path.')
  const at = { pane: 'canvas', folder: session?.folder ?? args.folder, path: session?.path ?? args.path, chat }
  session = await openFile(at, { make })
  // Somebody asked for the same file a moment ago, without making it.
  if (session.status === 'missing' && make) session = await openFile(at, { make })
  if (session.status === 'missing') throw Error(`There is no ${at.path}. canvas_open starts a new one.`)
  if (session.status === 'elsewhere') throw Error(`${at.path} is open in another window. The user has to close it there first.`)
  if (session.status !== 'open') throw Error(`${at.path} cannot be opened: ${session.problem}`)
  // The person sees what the model works on. Whoever closes it meanwhile does not get it back before their next order.
  const order = orderOf(chat)
  if (!session.panes && (!session.drawn || session.order !== order)) open(at, { where: 'side' })
  session.order = order
  // Without a canvas that can draw, the sizes of texts are only guesses.
  await until(() => session.drawn, 8000)
  return session
}

/** The answer to a look while nothing is open. Every design begins with one, so this is no error. */
async function nothingOpen(folder, chat) {
  const files = await ask('design', 'files', { folder })
  const more = files.length > 20 ? ` and ${files.length - 20} more` : ''
  const home = state.cards[chat]?.copy_of
  const theirs = home && meant({ folder: home })
  return [
    theirs && `The user has ${theirs.path} open, but in the project itself. This chat works in a separate copy and does not see that file. If the request is about it, say so and stop.`,
    files.length ? `No design${theirs ? ' of the copy' : ''} is open. Designs in this folder: ${files.slice(0, 20).join(', ')}${more}. canvas_open shows one of them or starts another.`
      : `${theirs ? 'The copy has no design.' : 'No design is open, and this folder has none.'} canvas_open starts one. Name it after what it shows, such as design/login.fig.`,
  ].filter(Boolean).join('\n')
}

function pageOf(session, id) {
  const { graph, state } = session.editor
  return graph.getNode(id ?? state.currentPageId)
}

function look(session, id) {
  const { graph, state } = session.editor
  const page = pageOf(session)
  if (id !== undefined && id !== null && id !== '' && String(id) !== page.id) {
    const node = layerOf(session.editor, id)
    if (node.type !== 'CANVAS') return outline(graph, [node.id], { full: true })
    return outline(graph, node.childIds) || 'This page is empty.'
  }
  const others = graph.getPages().filter((one) => one.id !== page.id)
  const selected = [...state.selectedIds].slice(0, 20)
  return [
    `${session.path}, page "${page.name}"`,
    others.length && `Other pages: ${others.slice(0, 20).map((one) => `${one.id} "${one.name}"`).join(', ')}`,
    selected.length && `Selected by the user: ${selected.join(', ')}`,
    outline(graph, page.childIds) || 'The page is empty.',
  ].filter(Boolean).join('\n')
}

async function change(session, steps, chat) {
  const { editor } = session
  // The person may be drawing or typing right now.
  await until(() => !editor.isInteractiveEditing() && !editor.state.editingTextId, 10_000)
  await session.finish()
  if (session.conflict) throw Error(`${session.path} was changed outside the app. The user has to choose a version on the canvas first.`)
  if (session.gone) throw Error(`${session.path} was deleted. The user has to close it or save it again on the canvas first.`)
  if (session.problem) throw Error(`${session.path} cannot be saved: ${session.problem}`)
  const order = orderOf(chat)
  const before = session.before?.order === order ? session.before : { order, bytes: session.bytes }
  const empty = !pageOf(session).childIds.length

  const done = runSteps(editor, steps, order)
  const failed = done.failed.map(({ n, why }) => `Step ${n} did not work: ${why}.`)
  if (!done.worked) throw Error(failed.join('\n'))
  session.before = before
  await editor.loadFontsForNodes([...done.added, ...done.touched].filter((id) => editor.graph.getNode(id)))
  if (empty) editor.zoomToFit()
  await session.save()
  if (session.dirty) throw Error(`The change is on the canvas, but it could not be saved: ${session.problem || `the file was ${session.gone ? 'deleted' : 'changed outside the app'}`}.`)
  return [
    `${done.worked} of ${steps.length} steps worked.`,
    ...failed,
    ...done.notes,
    done.added.length && `New layers:\n${outline(editor.graph, done.added.filter((id) => !done.added.includes(editor.graph.getNode(id).parentId)), { most: 600 })}`,
    done.touched.length && `Now:\n${[...new Set(done.touched)].filter((id) => editor.graph.getNode(id) && !done.added.includes(id)).slice(0, 10).map((id) => line(editor.graph.getNode(id))).join('\n')}`,
  ].filter((part) => part && !part.endsWith(':\n')).join('\n')
}

async function code(session, id) {
  const { graph } = session.editor
  const node = layerOf(session.editor, id)
  if (node.type === 'CANVAS') throw Error('This is the whole page. Name one layer of it.')
  const { layerCode } = await import('@open-pencil/core/io')
  const [page] = await layerCode(graph, [node.id], { framework: 'html', styling: 'css' })
  if (page.content.length <= LONGEST_CODE) return page.content
  throw Error(`"${node.name}" is too large for one answer. Take the layers in it one by one:\n${outline(graph, node.childIds, { most: 500 })}`)
}

export async function run(tool, args, chat) {
  if (tool === 'canvas_open') return look(await design(args, chat, { make: true }))
  if (tool === 'canvas_look') return args.path || meant(args) ? look(await design(args, chat), args.id) : nothingOpen(args.folder, chat)
  if (tool === 'canvas_change') return change(await design(args, chat, { make: true }), args.steps, chat)
  if (tool === 'canvas_code') return code(await design(args, chat), args.id)
  throw Error(`There is no tool called ${tool}.`)
}
