// Copy, cut and paste on the canvas. Layers can be pasted into every design of this window; other programs get their text.
import { onUnmounted } from 'vue'
import { attempt } from '../store.js'

/** What was copied last: the layers, and the text that went to the clipboard for them. */
let copied = null

/** `inside` says whether the canvas has the keyboard. */
export function useClipboard(editor, inside) {
  const ours = () => inside() && !document.activeElement.closest('input, textarea, select, [role="dialog"]')

  function copy(event) {
    const nodes = editor.getSelectedNodes()
    if (!ours() || !nodes.length) return
    event.preventDefault()
    const text = nodes.map((node) => node.text || node.name).join('\n')
    event.clipboardData.setData('text/plain', text)
    copied = { text, layers: editor.prepareCopy() }
    if (event.type === 'cut') editor.deleteSelected()
  }

  async function paste(event) {
    if (!ours()) return
    event.preventDefault()
    const { width, height } = editor.getViewportSize()
    const { x, y } = editor.screenToCanvas(width / 2, height / 2)
    const images = [...event.clipboardData.files].filter((file) => file.type.startsWith('image/'))
    const text = event.clipboardData.getData('text/plain').replaceAll('\r\n', '\n')
    await attempt(async () => {
      if (images.length) await editor.placeFiles(images, x, y)
      else if (copied?.text === text) await editor.pasteSnapshot((await copied.layers).snapshot)
      else await editor.pasteText(text, x, y)
    })
  }

  const events = { copy, cut: copy, paste }
  for (const [name, does] of Object.entries(events)) document.addEventListener(name, does)
  onUnmounted(() => Object.entries(events).forEach(([name, does]) => document.removeEventListener(name, does)))
}
