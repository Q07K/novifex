// The work that was handed over from a chat, for the list above the message box and for the reports in the chat.
import { CircleCheck, CirclePause, LoaderCircle, OctagonX, TriangleAlert } from '../ui/icons.js'
import { ask } from '../engine.js'
import { piece } from '../pieces.js'
import { attempt } from '../store.js'
import { words } from '../words.js'
import { textOf } from './said.js'

export const t = words({
  en: {
    reviewAll: 'Review everything that was done in this chat so far.',
    stop: 'Stop this helper',
    report: 'Bring its report',
    reportOf: 'Report',
    reportAbout: 'The model knows this report only if you bring it into a message.',
    noReport: 'This helper has written no report.',
    working: 'Working',
    asking: 'Waits for you',
    idle: 'Done',
    stopped: 'Stopped',
    failed: 'Failed',
  },
  ko: {
    reviewAll: '지금까지 이 채팅에서 한 일을 모두 검토해 주세요.',
    stop: '이 도우미 멈추기',
    report: '보고 가져오기',
    reportOf: '보고',
    reportAbout: '이 보고를 메시지에 넣어 보내야 모델도 압니다.',
    noReport: '이 도우미는 보고를 쓰지 않았습니다.',
    working: '일하는 중',
    asking: '답을 기다림',
    idle: '끝남',
    stopped: '멈춤',
    failed: '실패',
  },
})

export const TONES = { working: 'info', idle: 'success', stopped: 'plain', failed: 'danger', asking: 'warning' }
/** A state looks the same here as in the lists of chats. */
export const ICONS = { working: LoaderCircle, idle: CircleCheck, stopped: CirclePause, failed: OctagonX, asking: TriangleAlert }
export const phase = (card) => (card.state in TONES ? card.state : 'working')

export const stop = (card) => attempt(() => ask('chat', 'stop', { chat: card.id }))

/** What a helper is told. A review without words is about everything. */
export const taskFor = (role, { text, pieces }) => textOf({ text: role === 'review' && !text.trim() && !pieces.length ? t('reviewAll') : text, pieces })

/** A report is as long as it has to be, so it is not shortened as other pieces are. */
export const reportPiece = (card, text) => ({ ...piece({ kind: 'quote', title: t('reportOf'), from: card.title, text }), text })
