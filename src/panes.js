// Everything a tab can show. A tab holds a small plain object `at` that says what: { pane: 'chat', chat: 'abc' }.
// Each component gets it as the prop `at`, fills the whole space and draws its own frame with ui/Pane.vue.
import { AppWindow, ChartNoAxesColumn, ChartPie, FileDiff, FileText, Folder, GitBranch, Globe, MessageCircleQuestionMark, MessageSquare, PenTool, Puzzle, Settings, Shapes, Plus, SquareTerminal } from './ui/icons.js'
import { defineAsyncComponent } from 'vue'
import { hostOf } from './browser/addresses.js'
import { titleOf } from './browser/titles.js'
import { closeTerminal, hasTerminal, programsIn } from './host.js'
import { isCopy, projectOf } from './projects/projects.js'
import { state } from './store.js'
import { live } from './terminal/live.js'
import { words } from './words.js'

const t = words({
  en: { new: 'New chat', review: 'Changes', artifacts: 'Results', preview: 'Preview', canvas: 'Canvas', browser: 'Browser', evaluate: 'Model tests', extend: 'Extensions', settings: 'Settings', worktrees: 'Copies', files: 'Files', terminal: 'Terminal', side: 'Side question', context: 'Context', nameless: 'Chat' },
  ko: { new: '새 채팅', review: '바뀐 파일', artifacts: '결과물', preview: '미리보기', canvas: '캔버스', browser: '브라우저', evaluate: '모델 시험', extend: '확장', settings: '설정', worktrees: '워크트리', files: '파일', terminal: '터미널', side: '곁에서 묻기', context: '컨텍스트', nameless: '채팅' },
})

const last = (path = '') => path.split(/[\\/]/).filter(Boolean).at(-1) ?? ''
const chatTitle = (at) => at.title ?? state.cards[at.chat]?.title ?? ''

/**
 * `title(at)` is short: the tab also has the name of the project, see projects/projects.js. `nameOf(at)` below has both.
 * `closed(at)` is called when the person closes the tab, but not when it moves to another window. `goesOn(at)` says whether what it
 * holds has gone on while the page loaded, and `holds(at)` gives the names of the programs that end with it.
 */
export const panes = {
  /** { folder } optional */
  new: { icon: Plus, title: () => t('new'), view: defineAsyncComponent(() => import('./chat/NewChat.vue')) },
  /** { chat, title }: the title is only for chats that are not in the list */
  chat: { icon: MessageSquare, title: chatTitle, view: defineAsyncComponent(() => import('./chat/Chat.vue')) },
  /** { chat, path } */
  review: { icon: FileDiff, title: () => t('review'), view: defineAsyncComponent(() => import('./review/Review.vue')) },
  /** { folder } */
  worktrees: { icon: GitBranch, title: () => t('worktrees'), view: defineAsyncComponent(() => import('./review/Worktrees.vue')) },
  /** { chat, name } */
  artifacts: { icon: Shapes, title: () => t('artifacts'), view: defineAsyncComponent(() => import('./design/Artifacts.vue')) },
  /** { folder, path, chat }: an HTML file of the project whose elements can be picked */
  preview: { icon: AppWindow, title: (at) => (at.path ? at.path.split('/').at(-1) : t('preview')), view: defineAsyncComponent(() => import('./design/Preview.vue')) },
  /** { folder, path, chat }: a .fig file */
  canvas: { icon: PenTool, title: (at) => (at.path ? at.path.split('/').at(-1) : t('canvas')), view: defineAsyncComponent(() => import('./canvas/Canvas.vue')) },
  /** { folder, path, line, chat }: the files of a folder and the one that is open. With `alone`, only that file, in a tab of its own */
  files: { icon: Folder, iconOf: (at) => (at.alone ? FileText : Folder), title: (at) => (at.alone ? last(at.path) : t('files')), view: defineAsyncComponent(() => import('./files/Files.vue')) },
  /** { id, folder, shell, chat }: see terminal/open.js. `shell` is an id of `shells()` in host.js */
  terminal: { icon: SquareTerminal, title: (at) => [t('terminal'), live.get(at.id)?.number].filter(Boolean).join(' '), closed: ({ id }) => void closeTerminal(id).catch(() => {}), goesOn: ({ id }) => hasTerminal(id), holds: ({ id }) => programsIn(id), view: defineAsyncComponent(() => import('./terminal/Terminal.vue')) },
  /** { chat, side }: questions beside the main chat `chat`. `side` is the id of the chat they are in, or '' before the first one */
  side: { icon: MessageCircleQuestionMark, title: () => t('side'), view: defineAsyncComponent(() => import('./chat/Aside.vue')) },
  /** { chat } */
  context: { icon: ChartPie, title: () => t('context'), view: defineAsyncComponent(() => import('./context/Context.vue')) },
  /** { url, chat } */
  browser: { icon: Globe, title: ({ url = '' }) => titleOf(url) || hostOf(url) || t('browser'), view: defineAsyncComponent(() => import('./browser/Browser.vue')) },
  /** {} */
  evaluate: { icon: ChartNoAxesColumn, title: () => t('evaluate'), view: defineAsyncComponent(() => import('./models/Evaluate.vue')) },
  /** { folder } */
  extend: { icon: Puzzle, title: () => t('extend'), view: defineAsyncComponent(() => import('./extend/Extend.vue')) },
  /** { page }: "servers", "permissions", "memory", "looks" or "about" */
  settings: { icon: Settings, title: () => t('settings'), view: defineAsyncComponent(() => import('./models/Settings.vue')) },
}

/** What tells a tab from another one with the same name: the chat that its page is about, or the copy that its folder is. */
function whose(at) {
  if (['review', 'artifacts', 'side', 'context'].includes(at.pane)) return chatTitle(at)
  return at.pane !== 'chat' && at.folder && isCopy(at.folder) ? last(at.folder) : ''
}

/**
 * { project, title, name, whose, full }: what a tab is called, with the name of its project if it has one. `full` is for a list, where
 * nothing else tells two of them apart.
 */
export function nameOf(at) {
  const title = panes[at.pane].title(at) || t('nameless')
  const project = projectOf(at)?.name ?? ''
  const [name, of] = [[project, title].filter(Boolean).join(' / '), whose(at)]
  return { project, title, name, whose: of, full: [name, of].filter(Boolean).join(' · ') }
}

/** The programs that end with this tab. Nobody waits long for their names, because they are only a help. */
export async function programsOf({ at }) {
  const late = new Promise((done) => setTimeout(done, 1000, []))
  return Promise.race([panes[at.pane].holds?.(at).catch(() => []) ?? [], late])
}
