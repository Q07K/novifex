// Runs in every frame of a page that the app draws itself, see chromium.rs. Its world is one of its own, so the page
// neither sees it nor can use it. It tells what the pictures of a browser without a window do not show: the title, the
// shape of the mouse, the words of a tooltip, and the list of a field to choose from.
globalThis.novifexSeen ??= (() => {
  const tell = (what) => globalThis.novifexShown(JSON.stringify(what))

  if (window === window.top) {
    let last = ''
    const look = () => document.title !== last && tell({ title: (last = document.title) })
    // A page can change it in many ways, and nobody needs it at once.
    setInterval(look, 300)
    for (const name of ['DOMContentLoaded', 'load']) addEventListener(name, look)
    look()
  }

  /** Whether there are letters right there, and not only somewhere in the element. */
  function isOnText(x, y) {
    const node = document.caretRangeFromPoint(x, y)?.startContainer
    if (node?.nodeType !== Node.TEXT_NODE) return false
    const range = document.createRange()
    range.selectNodeContents(node)
    return [...range.getClientRects()].some((box) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom)
  }

  const BUTTONS = 'input:is([type=button], [type=submit], [type=reset], [type=checkbox], [type=radio], [type=range], [type=file], [type=color], [type=image])'
  function shapeOver(element, { clientX, clientY }) {
    const { cursor, userSelect } = getComputedStyle(element)
    // A picture of the page's own comes with a name for the case that it cannot be shown.
    if (cursor !== 'auto') return cursor.split(',').at(-1).trim()
    if ((element.matches('input, textarea') && !element.matches(BUTTONS)) || element.isContentEditable) return 'text'
    return userSelect !== 'none' && !element.closest('button, select, label') && isOnText(clientX, clientY) ? 'text' : 'default'
  }

  let shape = ''
  addEventListener('mousemove', (event) => {
    const [element] = event.composedPath()
    if (!(element instanceof Element)) return
    const now = { cursor: shapeOver(element, event), hint: element.closest('[title]')?.title ?? '' }
    if (JSON.stringify(now) === shape) return
    shape = JSON.stringify(now)
    tell(now)
  }, { capture: true, passive: true })

  let field = null
  function offer(event, select, at) {
    if (!event.isTrusted || !(select instanceof HTMLSelectElement) || select.disabled || select.multiple || select.size > 1) return
    event.preventDefault()
    select.focus()
    field = select
    const { x, y, width, height } = select.getBoundingClientRect()
    const options = [...select.options].map((option) => ({ text: option.label, group: option.parentElement.label ?? '', disabled: option.disabled || Boolean(option.parentElement.disabled), chosen: option.selected, hidden: option.hidden }))
    // A frame does not know where in the page it stands. But we know where the person pressed.
    tell({ list: { options, box: { x, y, width, height }, at, inside: window !== window.top } })
  }
  addEventListener('mousedown', (event) => event.button === 0 && offer(event, event.composedPath()[0].closest?.('select'), { x: event.clientX, y: event.clientY }), true)
  addEventListener('keydown', (event) => {
    if (event.key === ' ' || event.key === 'Enter' || (event.altKey && /^Arrow(Up|Down)$/.test(event.key))) offer(event, event.composedPath()[0], null)
  }, true)

  // A new window would end at once, see chromium.rs. The page itself goes there, as with every link that opens one.
  for (const name of ['click', 'auxclick']) addEventListener(name, (event) => {
    const link = event.composedPath().find((element) => element instanceof HTMLAnchorElement && element.href)
    const opens = event.button === 1 || (event.button === 0 && (event.ctrlKey || event.metaKey || event.shiftKey))
    if (!link || !opens || !event.isTrusted || event.defaultPrevented) return
    event.preventDefault()
    location.href = link.href
  })

  return {
    /** The person chose this one of the list. */
    choose(number) {
      const option = field?.options[number]
      if (!option || option.disabled || option.selected) return
      option.selected = true
      for (const name of ['input', 'change']) field.dispatchEvent(new Event(name, { bubbles: true, composed: name === 'input' }))
    },
  }
})()
