// What runs inside a page to read it and to find things in it. It lives in a world of its own there: the page's scripts
// see neither it nor its numbers. It has to be one function without outside names, because it is sent as text.

/**
 * `most` is how many elements the person can pick together. `finder` is that of ../design/again.js, and `pinner` that of
 * ../comments/pins.js.
 */
export function inPage(most, finder, pinner) {
  /** An element keeps its number as long as it lives, and no number is used twice. */
  const numbers = new WeakMap()
  /** number → { element, who } as they were told to the model. */
  const told = new Map()
  let last = 0
  /** Lines and controls that the model has been shown. */
  let shown = new Set()

  const CONTROL = `a[href],button,input,select,textarea,summary,[contenteditable=""],[contenteditable="true"],${['button', 'link', 'checkbox', 'radio', 'switch', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'option', 'combobox', 'textbox', 'searchbox', 'slider', 'spinbutton', 'treeitem'].map((role) => `[role="${role}"]`)}`
  const TEXTLESS = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'svg', 'AUDIO', 'OBJECT'])

  const clean = (text, most = 120) => {
    const short = (text ?? '').replace(/\s+/g, ' ').trim()
    return short.length > most ? `${short.slice(0, most)}…` : short
  }
  // Korean and similar text takes about one token for each letter, English about one for four.
  const weigh = (text) => {
    let sum = 0
    for (let i = 0; i < text.length; i++) sum += text.charCodeAt(i) < 0x2e80 ? 0.27 : 1
    return sum + 1
  }

  function role(element) {
    const given = element.getAttribute('role')
    if (given) return given.split(' ')[0]
    switch (element.localName) {
      case 'a':
        return 'link'
      case 'summary':
      case 'button':
        return 'button'
      case 'select':
        return 'select'
      case 'textarea':
        return 'textbox'
      case 'input':
        if (['button', 'submit', 'reset', 'image'].includes(element.type)) return 'button'
        if (['checkbox', 'radio'].includes(element.type)) return element.type
        return ['text', 'search'].includes(element.type) ? 'textbox' : `${element.type} field`
    }
    return element.isContentEditable ? 'textbox' : 'clickable'
  }

  const isField = (element) => /^(input|select|textarea)$/.test(element.localName) || element.isContentEditable

  /** The words a person would use for it. Never what was typed into it, or the name would change while it is filled in. */
  function name(element, most) {
    const by = (element.getAttribute('aria-labelledby') ?? '').split(' ').map((id) => id && element.getRootNode().getElementById?.(id)?.innerText)
    const choices = [
      by.filter(Boolean).join(' '),
      element.getAttribute('aria-label'),
      isField(element) && [...(element.labels ?? [])].map((label) => label.innerText).join(' '),
      !isField(element) && element.innerText,
      element.localName === 'input' && ['button', 'submit', 'reset'].includes(element.type) && (element.value || element.type),
      element.getAttribute('alt') ?? element.querySelector?.('img[alt]')?.alt,
      element.getAttribute('placeholder'),
      element.getAttribute('title') ?? element.querySelector?.('title')?.textContent,
      element.getAttribute('name'),
    ]
    return clean(choices.find((choice) => choice && choice.trim()) || '', most)
  }

  const who = (element) => `${role(element)} "${name(element)}"`

  /** Nobody but the person should see what is in it: a password, a code to sign in, or the number of a card. */
  const isSecret = (element) => element.type === 'password' || /\b(?:(?:current|new)-password|one-time-code|cc-(?:number|csc|exp\S*))\b/.test(element.getAttribute('autocomplete') ?? '')

  function condition(element) {
    const notes = []
    if (element.localName === 'select') {
      const options = [...element.options].map((option) => clean(option.label, 40))
      notes.push(`= "${clean(element.selectedOptions[0]?.label ?? '')}"`, `of ${options.slice(0, 12).join(' | ')}${options.length > 12 ? ` | and ${options.length - 12} more` : ''}`)
    } else if (isSecret(element)) notes.push(element.value ? '= (hidden)' : '')
    else if (['checkbox', 'radio'].includes(element.type)) notes.push(element.checked ? '(on)' : '(off)')
    else if (isField(element) && role(element) !== 'button') {
      const value = clean(element.isContentEditable ? element.innerText : element.value)
      if (value) notes.push(`= "${value}"`)
    }
    for (const [attribute, word] of [['aria-checked', 'on'], ['aria-selected', 'selected'], ['aria-pressed', 'pressed'], ['aria-expanded', 'open']]) {
      if (element.getAttribute(attribute) === 'true') notes.push(`(${word})`)
    }
    if (element.matches(':disabled,[aria-disabled="true"]')) notes.push('(disabled)')
    // The bubble with this message belongs to the browser, so it is nowhere on the page.
    if (element.matches(':user-invalid')) notes.push(`(not accepted: ${clean(element.validationMessage)})`)
    return notes.filter(Boolean).join(' ')
  }

  const seen = (element) => element.checkVisibility({ opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true })
  const area = (element) => element.getBoundingClientRect()
  const big = ({ width, height }) => width > 1 && height > 1

  function isControl(element, style) {
    if (element.matches(CONTROL)) return element.type !== 'hidden'
    // Many pages make plain boxes clickable. The hand is what a person goes by.
    const above = element.parentElement
    return style.cursor === 'pointer' && element.localName !== 'label' && above && getComputedStyle(above).cursor !== 'pointer' && big(area(element))
  }

  function numberOf(element) {
    if (!numbers.has(element)) numbers.set(element, ++last)
    const number = numbers.get(element)
    told.set(number, { element, who: who(element) })
    return number
  }

  const PICTURES = { img: 'picture', canvas: 'drawing', video: 'video' }
  /** Without words, smaller ones are signs and dots. */
  const LARGE = 48
  /** So many without words are told of. A gallery must not take the room of everything else. */
  const FEW = 12
  let mute = 0
  const wordsOf = (element) => clean(element.getAttribute('aria-label') || element.alt)
  /** Without this, nobody could tell from the lines that there is a picture. */
  function pictureOf(element) {
    const { width, height } = area(element)
    const kind = PICTURES[element.localName]
    if (wordsOf(element)) return width > 1 && height > 1 ? `(${kind}: ${wordsOf(element)})` : ''
    if (width < LARGE || height < LARGE || ++mute > FEW + 1) return ''
    return mute > FEW ? '(more pictures without words)' : `(${kind} without words, ${Math.round(width)}×${Math.round(height)})`
  }
  /** Those with words gave the control its name. */
  const muteIn = (element) => [...element.querySelectorAll(Object.keys(PICTURES))].filter((inner) => !wordsOf(inner) && seen(inner)).slice(0, 3).map(pictureOf)

  const control = (element) => [`[${numberOf(element)}]`, who(element), condition(element), ...muteIn(element)].filter(Boolean).join(' ')

  /** The page as lines of text, from what is at the top of the screen now, until `budget` tokens are used. */
  function outline(budget) {
    const out = []
    mute = 0
    let run = ''
    let start = ''
    const full = () => budget <= 0
    const flush = () => {
      // Many of one size are told of once, or the end of the line would be cut off.
      const text = run.replace(/\s+/g, ' ').replace(/^[\s|]+|[\s|]+$/g, '').replace(/(\(\w+ without words, \d+×\d+\))(?: \1)+/g, (all, one) => `${one} ×${all.split(one).length - 1}`)
      run = ''
      if (!text || full()) return
      const line = start + clean(text, 600)
      start = ''
      budget -= weigh(line)
      if (!full() || !out.length) out.push(line)
    }
    const within = (r, clip) => r.bottom > clip.top && r.right > clip.left && r.top < clip.bottom && r.left < clip.right
    const viewport = { top: 0, left: 0, bottom: Infinity, right: Infinity }

    function walk(node, clip) {
      if (full()) return
      if (node.nodeType === Node.TEXT_NODE) return void (run += node.data)
      if (node.nodeType !== Node.ELEMENT_NODE || TEXTLESS.has(node.nodeName)) return
      if (node.localName === 'br') return void (run += ' ')
      const style = getComputedStyle(node)
      if (style.display === 'none') return
      const flows = style.display === 'contents' || style.display.startsWith('inline')
      if (style.display !== 'contents') {
        const r = area(node)
        if (!seen(node)) return
        if (style.position === 'fixed') clip = viewport
        // A box without a size of its own can still have content that shows.
        if (big(r) && !within(r, clip)) return
        const [x, y] = [style.overflowX, style.overflowY]
        if (y !== 'visible') {
          const hides = /hidden|clip/
          clip = {
            top: Math.max(clip.top, r.top),
            left: Math.max(clip.left, r.left),
            bottom: hides.test(y) && node !== document.body ? Math.min(clip.bottom, r.bottom) : clip.bottom,
            right: hides.test(x) && node !== document.body ? Math.min(clip.right, r.right) : clip.right,
          }
          if (clip.bottom - clip.top < 2 || clip.right - clip.left < 2) return
        }
      }
      if (isControl(node, style)) {
        if (!flows) flush()
        run += ` ${control(node)} `
        if (!flows) flush()
        // A clickable card can hold buttons of its own.
        if (role(node) === 'clickable') for (const inner of node.querySelectorAll(CONTROL)) if (seen(inner) && big(area(inner))) run += ` ${control(inner)} `
        return
      }
      if (node.localName === 'label' && node.control) {
        const own = node.control
        if (seen(own) && big(area(own))) {
          // Its words are the name of the control, which gets a line itself.
          if (node.contains(own)) walk(own, clip)
          return
        }
        // The real control is hidden behind a drawn one. Then the label is what a person clicks.
        numbers.has(node) || numbers.set(node, ++last)
        told.set(numbers.get(node), { element: node, who: who(node) })
        return void (run += ` [${numbers.get(node)}] ${role(own)} "${clean(node.innerText)}" ${condition(own)} `)
      }
      if (PICTURES[node.localName]) return void (run += ` ${pictureOf(node)} `)
      if (node.localName === 'iframe') {
        flush()
        const inner = node.contentDocument?.body
        if (inner) walk(inner, viewport)
        else if (big(area(node))) run += `(a frame from ${node.src ? new URL(node.src, location).host : 'elsewhere'}; its content cannot be read here)`
        return flush()
      }
      const cell = style.display === 'table-cell'
      if (!flows && !cell) flush()
      const level = /^h([1-6])$/.exec(node.localName)?.[1] ?? (node.getAttribute('role') === 'heading' ? 2 : 0)
      if (level) start = `${'#'.repeat(level)} `
      else if (node.localName === 'li') start = '- '
      const children = node.shadowRoot?.childNodes ?? (node.localName === 'slot' && node.assignedNodes().length ? node.assignedNodes({ flatten: true }) : node.childNodes)
      for (const child of children) walk(child, clip)
      if (cell) run += ' | '
      else if (!flows) {
        flush()
        start = ''
      }
    }

    // Behind an open dialog nothing can be used.
    const dialog = [...document.querySelectorAll('dialog:modal')].at(-1)
    if (dialog) out.push('(A dialog is open. The rest of the page is behind it.)')
    const root = document.documentElement
    if (root?.localName === 'svg') out.push(`(The page is a drawing, ${Math.round(area(root).width)}×${Math.round(area(root).height)}.)`)
    else if (root) walk(dialog ?? document.body ?? root, viewport)
    flush()
    if (full()) out.push('(There is more below. Scroll down to see it.)')
    if (!dialog && scrollY > 10) out.unshift('(The page is scrolled down. What is above is not listed.)')
    return out
  }

  const head = () => `${clean(document.title) || 'Page without a title'} — ${clean(location.href, 300)}`
  /** One line can hold many controls. Only those that changed are worth telling. */
  const parts = (line) => line.split(/ (?=\[\d+\] )/)

  function remember(lines) {
    shown = new Set([head(), ...lines.flatMap((line) => [line, ...parts(line)])])
  }

  /** The whole outline. Numbers go on after `from`, which counts for the pages before this one. */
  function look(from, budget) {
    last = Math.max(last, from)
    const lines = [head(), ...outline(budget)]
    remember(lines)
    return { lines, last }
  }

  /** Only what was not there at the last look. */
  function news(budget) {
    const all = [head(), ...outline(3000)]
    const fresh = all
      .filter((line) => !shown.has(line) && !line.startsWith('('))
      .map((line) => parts(line).filter((part) => !shown.has(part)).join(' '))
      .filter(Boolean)
    remember(all)
    const lines = fresh.filter((line) => (budget -= weigh(line)) > 0)
    return { lines, more: fresh.length > lines.length, last }
  }

  /** The place on the screen, also of something in a frame. */
  function box(element) {
    // A link over two lines has a box around both. Its middle may belong to nothing.
    const r = [...element.getClientRects()].find(big) ?? area(element)
    let [x, y] = [r.left, r.top]
    for (let view = element.ownerDocument.defaultView; view !== window; view = view.parent) {
      const frame = view.frameElement
      x += area(frame).left + frame.clientLeft
      y += area(frame).top + frame.clientTop
    }
    return { left: x, top: y, right: x + r.width, bottom: y + r.height }
  }

  function under(x, y) {
    glass.style.pointerEvents = 'none'
    try {
      let hit = document.elementFromPoint(x, y)
      for (;;) {
        let inner = null
        if (hit?.localName === 'iframe' && hit.contentDocument) {
          x -= area(hit).left + hit.clientLeft
          y -= area(hit).top + hit.clientTop
          inner = hit.contentDocument.elementFromPoint(x, y)
        } else inner = hit?.shadowRoot?.elementFromPoint(x, y)
        if (!inner || inner === hit) return hit
        hit = inner
      }
    } finally {
      // Not before the end: a component looks through the whole page for what is at a place, so it would find the glass.
      if (!resting) glass.style.pointerEvents = 'auto'
    }
  }

  /** What is around it, also around the root of a component. */
  const above = (element) => element.parentElement ?? element.getRootNode().host

  const holds = (outer, inner) => {
    for (let at = inner; at; at = at.parentNode ?? at.host) if (at === outer) return true
    return false
  }

  /** The number of the one element that this selector fits, as a picked element has it, or how many there are instead. */
  function numberFor(selector) {
    let found = []
    try {
      found = all(selector)
    } catch {
      // The model may have made one up.
    }
    return found.length === 1 ? { number: numberOf(found[0]), last } : { count: found.length }
  }

  /** Where to click for a number, or why not. */
  async function aim(number) {
    const item = told.get(number)
    if (!item?.element.isConnected) return { why: 'gone' }
    const { element } = item
    const now = who(element)
    if (now !== item.who) return { why: 'changed', now }
    element.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
    await new Promise((done) => setTimeout(done, 50))
    const r = box(element)
    const middle = (from, to, most) => (Math.max(from, 0) + Math.min(to, most)) / 2
    const [x, y] = [middle(r.left, r.right, innerWidth), middle(r.top, r.bottom, innerHeight)]
    if (!seen(element) || r.right - r.left < 1 || x < 0 || y < 0 || x > innerWidth || y > innerHeight) return { why: 'hidden', now }
    const hit = under(x, y)
    if (!hit || !(holds(element, hit) || holds(hit, element))) return { why: 'covered', now, by: hit ? clean(who(hit), 80) : '' }
    return { x, y, size: Math.min(r.right - r.left, r.bottom - r.top), now, name: name(element), kind: element.localName, type: element.type, disabled: element.matches(':disabled'), options: element.localName === 'select' ? [...element.options].map((option) => option.label.trim()) : null }
  }

  /**
   * Whether a picture of the page would show what only the person should see. A password is dots there. What is in the
   * frame of a payment service cannot be known.
   */
  const showsSecret = (root = document) => [...root.querySelectorAll('*')].some((element) => {
    const inner = element.shadowRoot ?? (element.localName === 'iframe' ? element.contentDocument : null)
    if (inner) return showsSecret(inner)
    if (element.localName === 'iframe') return /\bpayment\b/.test(element.allow) && big(area(element)) && seen(element)
    return isField(element) && element.type !== 'password' && isSecret(element) && !!element.value && seen(element)
  })

  /** What gets the keys. */
  function keyed() {
    let at = document.activeElement
    for (;;) {
      const inner = at?.shadowRoot?.activeElement ?? (at?.localName === 'iframe' ? at.contentDocument?.activeElement : null)
      if (!inner) return at
      at = inner
    }
  }
  const focused = (number) => holds(told.get(number).element, keyed())
  const keyedName = () => (keyed()?.matches(CONTROL) ? name(keyed()) : '')

  /** For fields that are no text, such as a list or a date. Says whether the field took the value. */
  function set(number, value) {
    const { element } = told.get(number)
    if (element.localName === 'select') {
      const options = [...element.options]
      const wanted = options.find((o) => o.label.trim() === value) ?? options.find((o) => o.value === value) ?? options.find((o) => o.label.trim().toLowerCase() === value.trim().toLowerCase())
      if (!wanted || wanted.disabled) return false
      element.value = wanted.value
      wanted.selected = true
    } else {
      const old = element.value
      element.value = value
      if (element.value !== value) {
        element.value = old
        return false
      }
    }
    element.dispatchEvent(new Event('input', { bubbles: true, composed: true }))
    element.dispatchEvent(new Event('change', { bubbles: true }))
    return true
  }

  /** Waits until the page stops changing, but not for ever. */
  function settle(quiet, most) {
    return new Promise((done) => {
      const end = () => {
        watcher.disconnect()
        clearTimeout(timer)
        clearTimeout(limit)
        done()
      }
      let timer = setTimeout(end, quiet)
      const limit = setTimeout(end, most)
      const watcher = new MutationObserver(() => {
        clearTimeout(timer)
        timer = setTimeout(end, quiet)
      })
      watcher.observe(document, { subtree: true, childList: true, attributes: true, characterData: true })
    })
  }

  /** ">>>" leads into a component. */
  function selector(element) {
    const root = element.getRootNode()
    const single = (text) => root.querySelectorAll(text).length === 1
    const parts = []
    for (let at = element; at?.nodeType === Node.ELEMENT_NODE; at = at.parentElement) {
      if (at.id && single(`#${CSS.escape(at.id)}`)) {
        parts.unshift(`#${CSS.escape(at.id)}`)
        break
      }
      const mark = at.getAttribute('data-testid')
      let part = at.localName + (mark ? `[data-testid="${CSS.escape(mark)}"]` : [...at.classList].filter((c) => /^[a-z][\w-]{1,30}$/i.test(c)).slice(0, 2).map((c) => `.${c}`).join(''))
      const like = [...(at.parentElement?.children ?? [])].filter((other) => other !== at && other.matches(part))
      if (like.length) part += `:nth-child(${[...at.parentElement.children].indexOf(at) + 1})`
      parts.unshift(part)
      // A bare "span" is the only one until somebody adds another.
      if (/[.[]/.test(part) && single(parts.join(' > '))) break
    }
    const holder = root.host ?? root.defaultView?.frameElement
    return (holder ? `${selector(holder)} >>> ` : '') + parts.join(' > ')
  }

  /** The styles that say how it looks, without those that change nothing. */
  function styles(element) {
    const style = getComputedStyle(element)
    const plain = new Set(['', 'none', 'normal', 'auto', '0px', 'static', 'rgba(0, 0, 0, 0)', 'transparent'])
    const wanted = { color: style.color, background: style.backgroundColor, font: `${style.fontWeight} ${style.fontSize}/${style.lineHeight} ${style.fontFamily.split(',')[0]}`, display: style.display, position: style.position, gap: style.gap, padding: style.padding, margin: style.margin, border: style.borderTopWidth === '0px' ? '' : `${style.borderTopWidth} ${style.borderTopStyle} ${style.borderTopColor}`, 'border-radius': style.borderRadius }
    return Object.entries(wanted).filter(([, value]) => !plain.has(value)).map(([key, value]) => `${key}: ${value}`).join('; ')
  }

  // What asks for a new window opens in this one, see browser.rs. A form would arrive there without what was filled in.
  addEventListener('submit', ({ target: form, submitter }) => {
    const name = submitter?.getAttribute('formtarget') || form.getAttribute('target')
    if (!name || /^_(self|parent|top)$/i.test(name)) return
    // Another name can be that of a frame. Inside of a frame, nobody knows the frames around it.
    if (!/^_blank$/i.test(name) && (top !== self || [...document.querySelectorAll('iframe, frame')].some((frame) => frame.name === name))) return
    submitter?.removeAttribute('formtarget')
    form.setAttribute('target', '_top')
  }, true)

  // Picking. The page must not notice what the person does there, so a sheet of glass lies over it. The glass takes the
  // mouse and shows what is under it and what is picked. A page can still have something above the glass, such as a menu
  // that opens later. So events also stop here, before any script of the page hears of them.

  let picking = false
  /** While the model uses the page, its clicks go through. */
  let resting = false
  let picked = []
  /** Elements inside the last picked one, to go back in. */
  let trail = []
  /** How many did not fit. */
  let left = 0
  /** Where in the last picked element the person has pressed, from 0 to 1. */
  let spot = null
  /** The comment whose pin they have pressed, or ''. */
  let pinned = ''
  /** Whether `seek` has picked that. */
  let sought = false
  /** Where the mouse is, and where its button went down. */
  let mouse = null
  let start = null

  // A drawing or an XML file makes no HTML elements unless told to.
  const newDiv = () => document.createElementNS('http://www.w3.org/1999/xhtml', 'div')
  const host = newDiv()
  host.style.cssText = 'all: initial !important; position: fixed !important; inset: 0 !important; display: block !important; pointer-events: none !important'
  host.popover = 'manual'
  const shadow = host.attachShadow({ mode: 'closed' })
  const sheet = (style) => {
    const it = newDiv()
    it.style.cssText = `position: fixed; box-sizing: border-box; ${style}`
    shadow.append(it)
    return it
  }
  const glass = sheet('inset: 0; pointer-events: auto')
  // The same marks as in the preview of results, see design/inside.js.
  const line = (color, width) => sheet(`border: ${width}px solid ${color}; outline: 1px solid #ffffff`)
  const hover = line('#7da7d9', 1)
  const drawn = line('#1f56b5', 1)
  const frames = Array.from({ length: most }, () => line('#1f56b5', 2))

  function put(mark, r) {
    mark.style.display = r ? 'block' : 'none'
    if (r) Object.assign(mark.style, { left: `${r.left}px`, top: `${r.top}px`, width: `${r.right - r.left}px`, height: `${r.bottom - r.top}px` })
  }

  /** The area between where the button went down and the mouse, once it is more than a click. */
  function dragged() {
    if (!start || !mouse) return null
    const [xs, ys] = [[start.x, mouse.x], [start.y, mouse.y]]
    const r = { left: Math.min(...xs), top: Math.min(...ys), right: Math.max(...xs), bottom: Math.max(...ys) }
    return Math.max(r.right - r.left, r.bottom - r.top) > 4 ? r : null
  }

  let frame = 0
  /** Again for every frame, because the page may scroll and change. */
  function draw() {
    cancelAnimationFrame(frame)
    if (!picking) return host.remove()
    // Nothing outside of an open dialog can take the mouse.
    const home = [...document.querySelectorAll('dialog:modal')].at(-1) ?? document.documentElement
    if (host.parentNode !== home) {
      home.append(host)
      host.showPopover()
    }
    const around = dragged()
    const below = mouse && !around && !resting && !pins.under(mouse.x, mouse.y) ? meant(under(mouse.x, mouse.y)) : null
    put(drawn, around)
    put(hover, below && !picked.includes(below) ? box(below) : null)
    frames.forEach((mark, n) => put(mark, picked[n]?.isConnected && picked[n].ownerDocument.defaultView ? box(picked[n]) : null))
    pins.draw()
    frame = requestAnimationFrame(draw)
  }

  /** Who points at the words or the icon of a button means the button. */
  function meant(element) {
    const control = element?.closest(CONTROL)
    return control && (element.closest('svg') || clean(control.innerText) === clean(element.innerText)) ? control : element
  }

  /** What lies in an area: the outermost elements that fit into it and can be seen there. */
  function within(r) {
    const found = []
    for (const element of document.querySelectorAll('body *')) {
      if (found.at(-1)?.contains(element)) continue
      const b = area(element)
      if (!big(b) || b.left < r.left || b.top < r.top || b.right > r.right || b.bottom > r.bottom || !seen(element)) continue
      const hit = under((b.left + b.right) / 2, (b.top + b.bottom) / 2)
      if (hit && (holds(element, hit) || holds(hit, element))) found.push(element)
    }
    return found
  }

  /** `found` says that they were looked for in a new page, and that nobody has pressed anything. */
  function pick(elements, at = null, pin = '', found = false) {
    picked = elements.slice(0, most)
    left = elements.length - picked.length
    const r = at && picked.length && box(picked.at(-1))
    const part = (value, from, to) => Math.min(1, Math.max(0, (value - from) / (to - from || 1)))
    spot = r ? { x: part(at.x, r.left, r.right), y: part(at.y, r.top, r.bottom) } : { x: 1, y: 0 }
    pinned = pin
    sought = found
    // The app gave this function to our world only.
    globalThis.novifexPicked('')
  }

  const EVENTS = ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerover', 'pointerout', 'mousedown', 'mousemove', 'mouseup', 'mouseover', 'mouseout', 'click', 'dblclick', 'auxclick', 'contextmenu', 'touchend', 'dragstart', 'selectstart']
  /** A page scrolls less smoothly while somebody listens to these, so only while the person picks. */
  const MOVES = ['wheel', 'touchstart', 'touchmove']
  const listen = (kinds) => kinds.forEach((kind) => addEventListener(kind, take, { capture: true, passive: false }))
  // Before any script of the page can do the same.
  listen(EVENTS)

  function take(event) {
    // What the page does by itself goes on.
    if (!picking || resting || !event.isTrusted) return
    event.preventDefault()
    event.stopImmediatePropagation()
    const here = { x: event.clientX, y: event.clientY }
    if (event.type === 'wheel') return roll(event)
    if (event.type === 'pointermove') mouse = here
    if (event.type === 'pointerout' && !event.relatedTarget) mouse = null
    if (event.type === 'pointerdown' && event.button === 0) start = mouse = here
    if (event.type === 'pointercancel') start = null
    if (event.type !== 'pointerup' || !start) return
    mouse = here
    const around = dragged()
    start = null
    choose(here, event.shiftKey, around)
  }

  /** The person has pressed at a place, or drawn an area. */
  function choose(here, more, around = null) {
    const pin = !around && pins.under(here.x, here.y)
    if (pin) return pick([], null, pin)
    const hit = around ? under((around.left + around.right) / 2, (around.top + around.bottom) / 2) : under(here.x, here.y)
    const inside = around ? within(around) : []
    const now = inside.length ? inside : [meant(hit)].filter(Boolean)
    if (!now.length) return
    trail = []
    // Who clicked on the words of a button can go back in to them.
    if (!inside.length) for (let at = hit; at !== now[0]; at = above(at)) trail.push(at)
    if (!more) return pick(now, around ? null : here)
    const others = picked.filter((element) => element.isConnected)
    pick(!around && others.includes(now[0]) ? others.filter((element) => element !== now[0]) : [...new Set([...others, ...now])], around ? null : here)
  }

  /** Moves what the mouse is over. The glass keeps the wheel away from everything but the page itself. */
  function roll({ clientX, clientY, deltaX, deltaY }) {
    for (let at = under(clientX, clientY); at; at = above(at)) {
      const { overflowX, overflowY } = getComputedStyle(at)
      if (at !== document.scrollingElement && !/auto|scroll/.test(overflowX + overflowY)) continue
      const [x, y] = [at.scrollLeft, at.scrollTop]
      at.scrollBy({ left: deltaX, top: deltaY, behavior: 'instant' })
      if (at.scrollLeft !== x || at.scrollTop !== y) return
    }
  }

  /** The person can come back to the page as it was, but after they have stopped picking. The app starts it again if need be. */
  const leave = (event) => event.isTrusted && setPicking(false)

  /** Starts it, goes on with nothing picked if it is `fresh`, or ends it. */
  function setPicking(on, fresh) {
    if (on === picking && !fresh) return
    const begins = on && !picking
    picking = on
    picked = []
    trail = []
    pinned = ''
    mouse = start = null
    // A page that writes itself anew has lost all of them.
    if (on) {
      listen([...EVENTS, ...MOVES])
      addEventListener('pagehide', leave, true)
    }
    else MOVES.forEach((kind) => removeEventListener(kind, take, true))
    if (begins) draw()
    // A page that is left or hidden draws no more frames.
    if (!on) host.remove()
  }
  const rest = (on) => {
    resting = on
    glass.style.pointerEvents = on ? 'none' : 'auto'
  }

  /** From the last picked element to the one around it, back in, or to the ones next to it. */
  function step(way) {
    const last = picked.at(-1)
    if (!last) return
    const next = {
      up: () => above(last),
      down: () => trail.pop() ?? last.shadowRoot?.firstElementChild ?? last.firstElementChild,
      left: () => last.previousElementSibling,
      right: () => last.nextElementSibling,
    }[way]()
    if (!next || next === host) return
    if (way === 'up') trail.push(last)
    else if (way !== 'down') trail = []
    pick([...new Set([...picked.slice(0, -1), next])])
  }

  /** Finds what was picked before the page came anew, or the comment that was open. Says how many elements are gone. */
  async function seek(olds, pin) {
    // An app may draw its elements some time after the page has loaded.
    for (const wait of [250, 500, 1000]) {
      if (olds.every((old) => again.find(old)) && (!pin || pins.elementOf(pin))) break
      await new Promise((done) => setTimeout(done, wait))
      // Meanwhile the person has gone on.
      if (picked.length || pinned) return 0
    }
    const found = olds.map(again.find).filter(Boolean)
    if (found.length || pin) pick([...new Set(found)], null, pin, true)
    return olds.length - found.length
  }
  /** Opens a comment without a press on its pin. */
  function open(id) {
    pins.elementOf(id)?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
    pick([], null, id)
  }

  const picks = () => ({ elements: picked.map(about), left, at: spot, pin: pinned ? pins.about(pinned) : null, width: innerWidth, height: innerHeight, found: sought })
  /** The last picked element belongs to a comment from now on, and nothing is picked any more. */
  function hold(id) {
    pins.hold(id, picked.at(-1))
    pick([])
  }
  /** Without a number, it is the element of the open comment. */
  const pickedAt = (n) => (n === undefined ? pins.elementOf(pinned) : picked[n])

  const words = (element) => clean(element.innerText ?? element.textContent, 200)
  const all = (path) => path.split(' >>> ').reduce((from, part) => from.flatMap((one) => [...(one.contentDocument ?? one.shadowRoot ?? one).querySelectorAll(part)]), [document])
  const again = finder(all, words)
  const placeOf = (element) => {
    const { left: x, top: y, right, bottom } = box(element)
    return { x, y, width: right - x, height: bottom - y }
  }
  const pins = pinner(shadow, again.stay, placeOf)

  /** What our page shows of an element. */
  function about(element) {
    const r = area(element)
    return {
      tag: element.localName,
      role: element.matches(CONTROL) || element.hasAttribute('role') ? role(element) : '',
      name: name(element, 60),
      selector: selector(element),
      text: words(element),
      row: again.row(element),
      others: again.others(element),
      size: `${Math.round(r.width)} × ${Math.round(r.height)}`,
      box: placeOf(element),
      styles: styles(element),
      outer: !!above(element),
      inner: trail.length > 0 || !!(element.shadowRoot ?? element).firstElementChild,
    }
  }

  /** The source map of a built file of this page, as text, or ''. */
  async function mapOf(url) {
    const answer = await fetch(url)
    const link = /\/\/# sourceMappingURL=(\S+)\s*$/.exec(answer.ok ? await answer.text() : '')?.[1]
    if (!link) return ''
    const map = await fetch(new URL(link, url))
    const text = map.ok ? await map.text() : ''
    // Our window would stand still while it reads more than this.
    return text.length < 5_000_000 ? text : ''
  }

  return { mapOf, look, news, showsSecret, numberFor, aim, focused, keyedName, set, settle, setPicking, rest, step, seek, open, picks, pickedAt, choose, hold, pick, roll, setPins: pins.set }
}

/**
 * Runs on an element among the page's own scripts, where frameworks keep what they know about it. The page can write
 * anything there, so all of it is only a hint. Gives { names, written, used, server }. `names` are the components around
 * it, from the inside out. `written` and `used` say where the element and the component around it are written, each as
 * { file, line, built, element }: `built` is a place in a built file, and `element` is what `lineIn` of source.js needs.
 * `server` is the address of a server for developers that gives out such files.
 */
export function sourceOf() {
  const fileOf = (type) => String(type?.__file ?? '')
  const nameOf = (type) => String(type?.displayName || type?.name || type?.__name || (/([^/\\]+)\.\w+$/.exec(fileOf(type)) ?? [])[1] || type?.render?.name || type?.type?.name || '')
  /** Names of components, each once. Built pages have shortened them to a letter or two. */
  function chain(one, next) {
    const names = []
    for (let n = 0; one && names.length < 4 && n < 50; one = next(one), n++) {
      const name = nameOf(one.type ?? one)
      if (name.length > 2 && names.at(-1) !== name) names.push(name)
    }
    return names
  }
  const words = (at) => (at.textContent ?? '').slice(0, 2000)
  const place = (at, known) => ({
    file: '',
    line: 0,
    built: '',
    element: { tag: at.localName, given: Object.fromEntries([...at.attributes].slice(0, 30).map(({ name, value }) => [name, value.slice(0, 500)])), words: words(at) },
    ...known,
  })
  /** Where React made something. Newer versions keep a call stack; its first place outside of the framework is it. */
  function made(one) {
    if (one?._debugSource) return { file: String(one._debugSource.fileName), line: one._debugSource.lineNumber }
    const places = String((one?._debugStack ?? one?.debugStack)?.stack ?? '').match(/(?:https?|webpack-internal|file):\/\/.+?:\d+:\d+/g) ?? []
    return { built: places.find((where) => !/node_modules|\/@|react-dom|react-server|\.next\//.test(where)) ?? '' }
  }
  const client = document.querySelector('script[src*="/@vite/client"]')?.src ?? ''
  const server = client.slice(0, Math.max(0, client.indexOf('@vite/client')))

  for (let at = this, n = 0; at && n < 40; at = at.parentElement, n++) {
    const key = Object.keys(at).find((k) => k.startsWith('__reactFiber$'))
    const fiber = key && at[key]
    const vue = at.__vnode?.ctx ?? at.__vueParentComponent
    const names = fiber ? chain(fiber._debugOwner, (one) => one._debugOwner ?? one.owner) : chain(vue, (one) => one.parent)
    const out = (known, used = null) => ({ names, written: place(at, known), used, server })

    const [, marked, row] = /^(.*?)(?::(\d+))?(?::\d+)?$/.exec(at.getAttribute('data-v-inspector') || at.getAttribute('data-source') || at.getAttribute('data-loc') || '') ?? []
    if (marked) return out({ file: marked, line: Number(row) || 0 })
    const astro = at.getAttribute('data-astro-source-file')
    if (astro) return out({ file: astro, line: parseInt(at.getAttribute('data-astro-source-loc')) || 0 })
    const svelte = at.__svelte_meta?.loc
    // Older versions count lines from 0, and only those tell the letter, too.
    if (svelte) return out({ file: String(svelte.file), line: svelte.line + ('char' in svelte ? 1 : 0) })
    if (fiber) return out(made(fiber), fiber._debugOwner ? place(at, made(fiber._debugOwner)) : null)
    if (vue) {
      const root = vue.subTree?.el
      const element = { tag: nameOf(vue.type), given: null, words: root?.nodeType === 1 ? words(root) : '' }
      return out({ file: fileOf(vue.type) }, vue.parent ? place(at, { file: fileOf(vue.parent.type), element }) : null)
    }
  }
  return { names: [], written: null, used: null, server }
}
