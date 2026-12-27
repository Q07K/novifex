// Names of the tasks and of what they check. The engine only speaks English.
import { language, words } from '../words.js'

export const t = words({
  en: {
    allDone: 'The model tests of {model} are finished.',
    endedEarly: 'The model tests ended early. The results so far are kept. {why}',
    context: '{n}K context',
    temperature: 'temperature {n}',
    thinking: 'earlier thoughts sent again',
  },
  ko: {
    allDone: '{model} 모델 시험이 끝났습니다.',
    endedEarly: '모델 시험이 중간에 끝났습니다. 지금까지의 결과는 남아 있습니다. {why}',
    context: '컨텍스트 {n}K',
    temperature: '온도 {n}',
    thinking: '앞서 한 생각 다시 보냄',
  },
})

const TASKS = {
  answer: ['읽고 답하기', '설정 파일 몇 개에서 값 두 개를 찾아 한 문장으로 답합니다.'],
  edit: ['한 곳만 고치기', '비슷한 줄이 아홉 개 있는 파일에서 한 줄만 고칩니다.'],
  korean: ['한국어로 답하기', '모임에서 받아 적은 글을 정해 준 모양 그대로 한국어로 정리합니다.'],
  schema: ['형식에 맞는 JSON 만들기', '풀어 쓴 문장을 스키마에 맞는 JSON 파일로 바꿉니다.'],
  recover: ['오류에서 빠져나오기', '오류 메시지가 말한 곳에 없는 파일을 찾아서 고칩니다. 틀린 곳이 하나 더 있습니다.'],
  rename: ['여러 파일 고치기', '파일 열두 개에서 함수 이름을 바꾸고, 비슷하게 생긴 이름은 그대로 둡니다.'],
  spread: ['흩어진 사실 모으기', '메모 열여섯 개를 따라가며 답을 찾습니다. 지난 내용도 섞여 있습니다.'],
  rule: ['규칙을 끝까지 지키기', '처음에 한 번 말한 규칙 두 개를 지키면서 글 열두 쪽을 씁니다.'],
}

const CHECKS = {
  'the port': '포트',
  'the time': '시간',
  'one sentence': '한 문장으로 답하기',
  'no file changed': '파일을 바꾸지 않기',
  'the new price': '새 가격',
  'nothing else in the file': '파일의 다른 곳은 그대로 두기',
  'exactly one place': '딱 한 곳만 고치기',
  'the other files': '다른 파일은 그대로 두기',
  'the date': '날짜',
  'the place': '장소',
  'the number of people': '사람 수',
  'the task of': '맡은 일:',
  'nothing before or after': '앞뒤에 다른 말 붙이지 않기',
  'only Korean': '한국어만 쓰기',
  'valid JSON': '올바른 JSON',
  'the schema': '스키마에 맞추기',
  'the order': '순서',
  'the dates': '날짜',
  'the nights': '묵는 날 수',
  'the payments': '내는 방법',
  'the phone numbers': '전화번호',
  'the sum': '합계',
  'the first mistake': '첫 번째 오류',
  'the second mistake': '두 번째 오류',
  'the new value': '새 값',
  'all other values': '나머지 값',
  'the project': '프로젝트',
  'the name': '이름',
  'the room': '방',
  'the form': '정해진 모양',
  'the notes': '원래 글은 그대로 두기',
  'the facts': '내용',
  'the rules': '규칙',
}

export function taskTitle(id, tasks) {
  return (language.value === 'ko' && TASKS[id]?.[0]) || tasks.find((task) => task.id === id)?.title || id
}

export const taskAbout = (task) => (language.value === 'ko' && TASKS[task.id]?.[1]) || task.about

/** "pages/lamp.md: the rules" and "the task of 김서연" keep the part that is a name. */
export function check(text) {
  if (language.value !== 'ko') return text
  const [, file, person, rest] = /^(\S+: )?(?:(the task of) )?(.*)$/.exec(text)
  return (file ?? '') + (person ? `${CHECKS[person]} ${rest}` : (CHECKS[rest] ?? rest))
}

const parts = (seconds) => ({ hours: Math.floor(seconds / 3600), minutes: Math.floor(seconds / 60) % 60, seconds: Math.floor(seconds % 60) })

/** "1m 12s". Hours come without seconds. */
export function duration(seconds) {
  const { hours, ...rest } = parts(Math.max(0, Math.round(seconds)))
  const shown = hours ? { hours, minutes: rest.minutes } : rest.minutes ? rest : { seconds: rest.seconds }
  // Zero would give an empty text.
  return new Intl.DurationFormat(language.value, { style: 'narrow', secondsDisplay: hours || rest.minutes ? 'auto' : 'always' }).format(shown)
}

/** For estimates: whole minutes. */
export function roughly(seconds) {
  const minutes = Math.max(1, Math.round(seconds / 60))
  return new Intl.DurationFormat(language.value, { style: 'long' }).format({ hours: Math.floor(minutes / 60), minutes: minutes % 60 })
}

export const day = (at, time = false) => new Intl.DateTimeFormat(language.value, { dateStyle: 'medium', timeStyle: time ? 'short' : undefined }).format(at)

export const host = (server) => server.replace(/^https?:\/\//, '').replace(/\/v1\/?$/, '')

/** "127.0.0.1:8080 · 32K context · Q4_K_M · temperature 0.7" */
export const place = ({ server, window, about, asked = {} }) =>
  [
    host(server), t('context', { n: Math.round(window / 1024) }), about?.quant, asked.temperature != null && t('temperature', { n: asked.temperature }),
    asked.send_thinking && t('thinking'), asked.extra && JSON.stringify(asked.extra),
  ].filter(Boolean).join(' · ')
