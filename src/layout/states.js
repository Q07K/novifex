// How a chat stands, as an icon and a word. Colour only repeats what they say.
import { Bot, CircleArrowOutUpRight, CircleCheck, CirclePause, Clock, LoaderCircle, MessageCircleQuestionMark, MessageSquare, OctagonX, TriangleAlert } from '../ui/icons.js'
import { ref } from 'vue'
import { language, words } from '../words.js'

const t = words({
  en: { asking: 'Needs you', failed: 'Failed', in_line: 'In line', reading: 'Reading', retrying: 'Trying again', writing: 'Writing', running: 'Running', stopped: 'Stopped', elsewhere: 'In use elsewhere', done: 'Done', idle: 'Finished', fork: 'Fork', now: 'now', m: '{n} min', h: '{n} h', d: '{n} d' },
  ko: { asking: '확인 필요', failed: '실패', in_line: '차례 기다림', reading: '읽는 중', retrying: '다시 시도 중', writing: '쓰는 중', running: '실행 중', stopped: '멈춤', elsewhere: '다른 곳에서 사용', done: '끝남', idle: '끝남', fork: '포크', now: '방금', m: '{n}분', h: '{n}시간', d: '{n}일' },
})

const looks = {
  asking: { icon: TriangleAlert, tone: 'warning' },
  failed: { icon: OctagonX, tone: 'danger' },
  in_line: { icon: Clock, tone: 'info' },
  reading: { icon: LoaderCircle, tone: 'info', turns: true },
  retrying: { icon: LoaderCircle, tone: 'warning', turns: true },
  writing: { icon: LoaderCircle, tone: 'info', turns: true },
  running: { icon: LoaderCircle, tone: 'info', turns: true },
  stopped: { icon: CirclePause, tone: '' },
  elsewhere: { icon: CircleArrowOutUpRight, tone: '' },
}

/** { icon, tone, turns, word }. `ended`: it finished and nobody has looked at it since. */
export function lookOf(card, ended = false) {
  if (looks[card.state]) return { ...looks[card.state], word: t(card.state) }
  if (ended) return { icon: CircleCheck, tone: 'success', word: t('done') }
  return { icon: { side: MessageCircleQuestionMark, agent: Bot }[card.kind] ?? MessageSquare, tone: '', word: t('idle') }
}

/** A fork often has the title of its origin, so lists say what it is before the time. */
export const forkIn = (card) => (card.kind === 'fork' ? `${t('fork')} · ` : '')

const now = ref(Date.now())
setInterval(() => (now.value = Date.now()), 30_000)

/** How long ago, in as few letters as possible. After a week, the date. */
export function ago(at) {
  const minutes = Math.floor((now.value - at) / 60_000)
  if (minutes < 1) return t('now')
  if (minutes < 60) return t('m', { n: minutes })
  if (minutes < 60 * 24) return t('h', { n: Math.floor(minutes / 60) })
  if (minutes < 60 * 24 * 7) return t('d', { n: Math.floor(minutes / 60 / 24) })
  return new Date(at).toLocaleDateString(language.value, { month: 'short', day: 'numeric' })
}
