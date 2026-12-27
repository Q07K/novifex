// Texts of the screen in English and Korean. Each folder keeps its own next to its components.
import { computed } from 'vue'
import { state } from './store.js'

/** "en" or "ko": the setting, or the language of the system. */
export const language = computed(() => {
  const wanted = state.settings.values.screen?.language || navigator.language || 'en'
  return wanted.startsWith('ko') ? 'ko' : 'en'
})

/**
 * const t = words({ en: { hello: 'Hello, {name}' }, ko: { hello: '{name} 님, 안녕하세요' } })
 * t('hello', { name: 'A' })
 */
export function words(texts) {
  return (key, values = {}) => {
    const text = texts[language.value][key] ?? texts.en[key] ?? key
    return text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '')
  }
}
