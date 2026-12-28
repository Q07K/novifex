// Which system this is, and what it calls its own programs, in English and Korean.
export const inApp = '__TAURI_INTERNALS__' in globalThis
const { userAgent } = navigator
/** 'windows', 'mac' or 'linux'. An ordinary browser shows the app as it is on Windows, where the pictures of the design come from. */
export const system = !inApp || userAgent.includes('Windows') ? 'windows' : userAgent.includes('Mac') ? 'mac' : 'linux'

export const { files: FILES, tasks: TASKS } = {
  windows: { files: { en: 'the Explorer', ko: '탐색기' }, tasks: { en: 'the Task Manager', ko: '작업 관리자' } },
  mac: { files: { en: 'the Finder', ko: 'Finder' }, tasks: { en: 'the Activity Monitor', ko: '활성 상태 보기' } },
  linux: { files: { en: 'the file manager', ko: '파일 관리자' }, tasks: { en: 'the system monitor', ko: '시스템 모니터' } },
}[system]
