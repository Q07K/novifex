// What a skill is for, in the language of the person. The skills of the app describe themselves in English, because the
// model reads that; all others say it as their author wrote it.
import { language, words } from '../words.js'

const ours = {
  'make-page': '짧은 설명으로 보기 좋은 웹 페이지나 화면을 만듭니다. 소개 페이지, 대시보드, 폼, 앱 화면에 씁니다.',
  'make-variants': '한 페이지를 서로 다른 디자인 셋으로 만들어 고르게 합니다. 어떤 모양이 좋을지 아직 모를 때 씁니다.',
  'improve-page': '이미 있는 페이지를 망가뜨리지 않고 더 보기 좋게 다듬습니다. 밋밋하거나 복잡해 보일 때 씁니다.',
  'design-system': '프로젝트의 디자인 시스템을 따르거나, 없으면 DESIGN.md와 tokens.css로 만듭니다. 여러 페이지의 모양을 맞출 때 씁니다.',
  'picture-to-code': '그림, 화면 캡처, 스케치, 캔버스에 그린 것을 HTML과 CSS로 옮깁니다.',
}
const t = words({
  en: { project: 'From this project: {about}' },
  ko: { project: '이 프로젝트의 스킬: {about}' },
})

export const aboutOf = (skill) => (language.value === 'ko' && skill.from === 'app' && ours[skill.name]) || skill.about

/** The same for a list where skills of all places stand together. People should see what came with a folder. */
export const aboutWithPlace = (skill) => (skill.from === 'project' ? t('project', { about: aboutOf(skill) }) : aboutOf(skill))
