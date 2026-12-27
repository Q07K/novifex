import { language } from '../words.js'
import { t } from './texts.js'

const time = (at) => new Intl.DateTimeFormat(language.value, { month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', hourCycle: 'h23' }).format(at)

/** The versions of a result as options for Pick.vue, newest first. */
export const versionsOf = (history) =>
  history.toReversed().map(({ version, by, at }) => ({ value: String(version), label: t('version', { n: version }), about: `${t(by === 'person' ? 'byYou' : 'byAgent')} · ${time(at)}` }))
