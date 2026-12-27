// Turns an artifact into a whole page for the frame, with our helper in front.
import { marked } from 'marked'
import { pinner } from '../comments/pins.js'
import { finder } from './again.js'
import helper from './inside.js?raw'
import { STYLES } from './heard.js'
import { withMarks } from './source.js'
import { t } from './texts.js'

const script = (text) => `<script>${text.replaceAll('</script', '<\\/script')}</` + 'script>'
const inside = script(helper.trim().replace('%STYLES%', STYLES.join(',')).replace("'%FIND%'", () => String(finder)).replace("'%PINS%'", () => String(pinner)))
const plain = (text) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;')

const reading = `<meta charset="utf-8"><style>
  :root { color-scheme: light dark }
  body { max-width: 720px; margin: 0 auto; padding: 24px; font: 16px/1.7 'Segoe UI', 'Malgun Gothic', system-ui, sans-serif; word-break: keep-all; overflow-wrap: anywhere }
  pre, code { font: 14px/1.6 'Cascadia Mono', Consolas, 'Malgun Gothic', monospace; background: light-dark(#f0eeed, #26241f); border-radius: 4px }
  code { padding: 2px 4px } pre { padding: 12px; overflow: auto } pre code { padding: 0 }
  table { border-collapse: collapse } th, td { padding: 4px 12px; border: 1px solid light-dark(#d5d2ce, #4a4640); text-align: start }
  blockquote { margin-inline: 0; padding-inline-start: 16px; border-inline-start: 3px solid light-dark(#d5d2ce, #4a4640) }
  img { max-width: 100% } a { color: light-dark(#1f56b5, #9cbcf5) }
</style>`

const middle = `<meta charset="utf-8"><style>
  :root { color-scheme: light dark }
  body { display: grid; min-height: 100vh; margin: 0; padding: 16px; box-sizing: border-box; place-items: center }
  svg { max-width: 100%; height: auto } #picture { width: 100% } #picture svg { display: block; margin: 0 auto } #wrong { justify-self: stretch; align-self: start; font: 14px/1.6 'Segoe UI', 'Malgun Gothic', sans-serif }
  pre { padding: 12px; overflow: auto; white-space: pre-wrap; font: 14px/1.6 'Cascadia Mono', Consolas, 'Malgun Gothic', monospace; background: light-dark(#f0eeed, #26241f) }
  #wrong p { color: light-dark(#a92a20, #ff9f94) }
</style>`

/** Draws the diagram, and again when the theme changes. A wrong diagram shows its error and its text. */
const drawing = (text) => `
  const text = ${JSON.stringify(text).replaceAll('<', '\\u003c')}
  const dark = matchMedia('(prefers-color-scheme: dark)')
  async function draw() {
    mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', suppressErrorRendering: true, theme: dark.matches ? 'dark' : 'neutral', fontFamily: "'Segoe UI', 'Malgun Gothic', sans-serif" })
    try {
      const { svg } = await mermaid.render('drawn', text)
      document.querySelector('#picture').innerHTML = svg
      parent.postMessage({ drawn: true }, '*')
    } catch (error) {
      document.querySelector('#picture').remove()
      const wrong = document.querySelector('#wrong')
      wrong.hidden = false
      wrong.querySelector('pre').textContent = error.message
      parent.postMessage({ problem: error.message }, '*')
    }
  }
  dark.addEventListener('change', draw)
  draw()`

/** What can be shown as a page. Everything else is only text. */
export const canShow = (kind) => ['html', 'svg', 'markdown', 'mermaid'].includes(kind)
/** Kinds whose elements stand in the source, so that they can be changed there. */
export const canChange = (kind) => kind === 'html' || kind === 'svg'

export async function toPage(kind, text) {
  if (kind === 'html') return inside + withMarks(text)
  if (kind === 'svg') return `${inside}<!doctype html>${middle}<body>${withMarks(text)}</body>`
  if (kind === 'markdown') return `${inside}<!doctype html>${reading}<body>${marked.parse(text)}</body>`
  // 2.6 MB, so it is loaded only for the first diagram.
  const { default: mermaid } = await import('mermaid/dist/mermaid.min.js?raw')
  return `${inside}<!doctype html>${middle}<body><div id="picture"></div><div id="wrong" hidden><p>${plain(t('noDiagram'))}</p><pre></pre><pre>${plain(text)}</pre></div>${script(mermaid)}${script(drawing(text))}</body>`
}
