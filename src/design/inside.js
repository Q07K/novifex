// Runs inside the shown page as a classic script, before anything of the page. It lets a person point at elements, and it
// makes up for what the lock takes away: links to a place in the page, and forms. page.js puts it there as text.
;((lines) => {
  const STYLES = '%STYLES%'.split(',')
  const finder = '%FIND%'
  const pinner = '%PINS%'
  const MOST = 6
  const say = (message) => parent.postMessage(message, '*')
  const own = document.currentScript
  own.remove()

  // What goes wrong in the page. The app shows it and can hand it to the agent. Something can go wrong with every
  // picture, so each problem is told once.
  const told = new Set()
  const wrong = (problem) => told.size < 20 && !told.has(problem) && told.add(problem) && say({ problem })
  addEventListener('error', (event) => event.message && wrong(`${event.message} (line ${event.lineno - lines})`))
  addEventListener('unhandledrejection', (event) => wrong(String(event.reason?.message ?? event.reason)))
  // The page has no address, so its own files seem to be at that of the app.
  const home = new URL('/', document.baseURI).href
  const readable = (path) => {
    try {
      return decodeURI(path)
    } catch {
      return path
    }
  }
  addEventListener('securitypolicyviolation', ({ blockedURI: at }) => {
    if (at.startsWith(home)) wrong(`Not loaded: ${readable(at.slice(home.length))}. It does not exist, or a page may not load it here.`)
    else if (/^https?:/.test(at)) wrong(`Blocked: ${at}`)
  })

  // The lock swallows these without a word.
  for (const [name, answer] of [['alert'], ['confirm', false], ['prompt', null]])
    window[name] = (text = '') => {
      say({ note: answer === undefined ? 'says' : 'asks', text: String(text) })
      return answer
    }
  // Scripts save a file with a link that is not in the page, so nobody hears the click.
  const { click } = HTMLElement.prototype
  HTMLElement.prototype.click = function () {
    if (!this.isConnected && this.localName === 'a' && this.hasAttribute('download')) say({ note: 'file' })
    click.call(this)
  }

  // The window of the app is not told when the focus comes back to this page.
  addEventListener('focus', () => say({ focused: true }))

  let wide = 0
  const measure = () => {
    const root = document.documentElement
    const now = root.scrollWidth > innerWidth + 1 ? root.scrollWidth : 0
    if (now !== wide) say({ wide: (wide = now) })
  }
  addEventListener('load', measure)
  addEventListener('resize', () => {
    measure()
    moved()
  })
  // Where a page stands among other things, it gets as much height as it needs.
  let tall = 0
  new ResizeObserver(() => {
    const now = Math.ceil(document.documentElement.getBoundingClientRect().height)
    if (now !== tall) say({ tall: (tall = now) })
  }).observe(document.documentElement)
  // What the app shows next to an element goes along with it.
  let next = 0
  function moved() {
    if (!next && (picked.length || pinned))
      next = setTimeout(() => {
        next = 0
        say({ boxes: picked.map(boxOf), pin: pinOf() })
      }, 30)
  }
  /** Where the open comment was last. Its element can come after the page, or move without a scroll. */
  let place = ''
  function follow() {
    const now = pinned && JSON.stringify(pins.about(pinned))
    if (now !== place) moved()
    place = now
  }
  addEventListener('scroll', moved, { capture: true, passive: true })

  let picking = false
  let picked = []
  /** How many more there were in the drawn area. */
  let left = 0
  let below = null
  /** Where the button went down, and the area drawn from there. */
  let start = null
  let area = null
  /** Where in the last picked element the person has pressed, from 0 to 1. */
  let spot = null
  /** The comment whose pin they have pressed, or ''. */
  let pinned = ''
  /** How small the app shows the page. */
  let scale = 1

  const host = document.createElement('div')
  host.style.cssText = 'all: initial; position: fixed; inset: 0; z-index: 2147483647; pointer-events: none'
  const shadow = host.attachShadow({ mode: 'closed' })
  const box = (color, width) => {
    const line = document.createElement('div')
    line.style.cssText = `position: fixed; display: none; box-sizing: border-box; border: ${width}px solid ${color}; outline: 1px solid #ffffff`
    shadow.append(line)
    return line
  }
  const hover = box('#7da7d9', 1)
  const drawn = box('#1f56b5', 1)
  const frames = Array.from({ length: MOST }, () => box('#1f56b5', 2))

  function put(line, place) {
    line.style.display = place ? 'block' : 'none'
    if (place) Object.assign(line.style, { left: `${place.x}px`, top: `${place.y}px`, width: `${place.width}px`, height: `${place.height}px` })
  }

  function draw() {
    if (!host.isConnected) document.documentElement.append(host)
    const placeOf = (element) => element?.isConnected && element.getBoundingClientRect()
    put(drawn, area)
    put(hover, picking && !area && !picked.includes(below) && placeOf(below))
    frames.forEach((line, n) => put(line, placeOf(picked[n])))
    pins.draw(1 / scale)
    follow()
    if (picking || picked.length) requestAnimationFrame(draw)
    else host.remove()
  }

  const name = (element) => {
    const classes = [...element.classList].slice(0, 2).map((c) => `.${CSS.escape(c)}`)
    return element.localName + classes.join('')
  }

  /** What is around it, also around the root of a component. */
  const above = (element) => element.parentElement ?? element.getRootNode().host
  /** Elements for a selector as below. */
  const all = (path) => path.split(' >>> ').reduce((from, part) => from.flatMap((one) => [...(one.shadowRoot ?? one).querySelectorAll(part)]), [document])
  const words = (element) => (element.innerText ?? element.textContent).replace(/\s+/g, ' ').trim().slice(0, 200).trim()

  const again = finder(all, words)
  const pins = pinner(shadow, again.stay, boxOf)

  /** ">>>" leads into a component. */
  function selector(element) {
    const root = element.getRootNode()
    const parts = []
    for (let at = element; at && at !== document.documentElement; at = at.parentElement) {
      if (at.id) {
        parts.unshift(`#${CSS.escape(at.id)}`)
        break
      }
      const same = [...(at.parentElement?.children ?? [])].filter((other) => other.localName === at.localName)
      parts.unshift(same.filter((other) => name(other) === name(at)).length > 1 ? `${name(at)}:nth-of-type(${same.indexOf(at) + 1})` : name(at))
      if (root.querySelectorAll(parts.join(' > ')).length === 1) break
    }
    return (root.host ? `${selector(root.host)} >>> ` : '') + parts.join(' > ')
  }

  // The colours of a box do nothing for a shape in a picture, and the other way round.
  const SHAPE = ['fill', 'stroke']
  const BOX = ['color', 'background-color']

  function boxOf(element) {
    const { x, y, width, height } = element.getBoundingClientRect()
    return { x, y, width, height }
  }
  function markOf(element) {
    const mark = element?.getAttribute('data-nx') ?? null
    return mark !== null && document.querySelectorAll(`[data-nx="${CSS.escape(mark)}"]`).length === 1 ? Number(mark) : -1
  }
  /** Its tag may have another number than when the comment was made. */
  const pinOf = () => pinned && pins.about(pinned) && { ...pins.about(pinned), mark: markOf(pins.elementOf(pinned)) }

  function about(element) {
    const styles = getComputedStyle(element)
    const others = element instanceof SVGElement && element.localName !== 'svg' ? BOX : SHAPE
    const tag = element.cloneNode(false).outerHTML.replace(/ data-nx="\d+"/, '').replace(/<\/[^<]*>$/, '')
    return {
      mark: markOf(element),
      selector: selector(element),
      tag,
      text: words(element),
      row: again.row(element),
      others: again.others(element),
      styles: Object.fromEntries(STYLES.filter((key) => !others.includes(key)).map((key) => [key, styles.getPropertyValue(key)])),
      box: boxOf(element),
    }
  }

  const tell = (more) => say({ picked: picked.map(about), over: left, at: spot, pin: pinOf(), ...more })
  function choose(elements, { here, pin = '', ...more } = {}) {
    const none = !picked.length
    picked = elements.slice(0, MOST)
    left = elements.length - picked.length
    const r = here && picked.at(-1)?.getBoundingClientRect()
    const part = (value, from, length) => Math.min(1, Math.max(0, (value - from) / (length || 1)))
    spot = r ? { x: part(here.clientX, r.x, r.width), y: part(here.clientY, r.y, r.height) } : { x: 1, y: 0 }
    pinned = pin
    tell(more)
    if (none && picked.length && !picking) draw()
  }

  /** What lies in an area: the outermost elements that fit into it and can be seen there. */
  function within(r) {
    const found = []
    for (const element of document.querySelectorAll('body *')) {
      if (found.at(-1)?.contains(element)) continue
      const b = element.getBoundingClientRect()
      if (b.width < 2 || b.height < 2 || b.left < r.x || b.top < r.y || b.right > r.x + r.width || b.bottom > r.y + r.height) continue
      const hit = document.elementFromPoint((b.left + b.right) / 2, (b.top + b.bottom) / 2)
      if (hit && (element.contains(hit) || hit.contains(element))) found.push(element)
    }
    return found
  }

  /** From the last chosen element to the one around it, inside it, or next to it. */
  function go(way) {
    const at = picked.at(-1) ?? pins.elementOf(pinned)
    if (!at?.isConnected) return choose(document.body.firstElementChild ? [document.body.firstElementChild] : [])
    const next = { up: above(at), down: at.shadowRoot?.firstElementChild ?? at.firstElementChild, left: at.previousElementSibling, right: at.nextElementSibling }[way]
    if (!next || next === host || next === document.documentElement) return
    next.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    choose([next])
  }

  const KEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' }
  const only = (event) => {
    event.preventDefault()
    event.stopImmediatePropagation()
  }
  const target = (event) => {
    const element = event.composedPath()[0]
    return element instanceof Element && element !== document.documentElement ? element : null
  }

  // Bound first and on the window, so the page itself never notices the pointing.
  for (const kind of ['pointerdown', 'pointerup', 'pointercancel', 'mousedown', 'mouseup', 'click', 'dblclick', 'submit'])
    addEventListener(
      kind,
      (event) => {
        if (!picking) return
        only(event)
        if (kind === 'pointerdown') {
          start = event.button ? null : event
          area = null
        } else if (kind === 'pointercancel') start = area = null
        if (kind === 'pointerup') start = null
        const element = target(event)
        if (kind !== 'click') return
        // This click is the end of drawing an area.
        if (area) {
          const inside = within(area)
          area = null
          if (inside.length) choose(event.shiftKey ? [...new Set([...picked, ...inside])] : inside)
          return
        }
        if (!element) return
        const pin = pins.under(event.clientX, event.clientY)
        if (pin) return choose([], { pin })
        if (!event.shiftKey) return choose([element], { here: event })
        choose(picked.includes(element) ? picked.filter((p) => p !== element) : [...picked.slice(1 - MOST), element], { here: event })
      },
      true,
    )
  addEventListener(
    'pointermove',
    (event) => {
      if (!picking) return
      below = pins.under(event.clientX, event.clientY) ? null : target(event)
      const [width, height] = start ? [Math.abs(event.clientX - start.clientX), Math.abs(event.clientY - start.clientY)] : [0, 0]
      if (area || Math.max(width, height) > 4) area = start && { x: Math.min(event.clientX, start.clientX), y: Math.min(event.clientY, start.clientY), width, height }
    },
    true,
  )
  document.addEventListener('pointerleave', () => (below = null))
  addEventListener(
    'keydown',
    (event) => {
      if (!picking) return
      if (KEYS[event.key]) go(KEYS[event.key])
      else if (event.key === 'Escape') say({ stopped: true })
      else return
      only(event)
    },
    true,
  )

  const show = (id) => document.getElementById(decodeURIComponent(id))?.scrollIntoView()

  // Without an address of its own, the page cannot even go to "#more", and the lock lets no form be sent.
  addEventListener('click', (event) => {
    if (event.defaultPrevented) return
    const link = event.composedPath().find((e) => e.localName === 'a' && e.hasAttribute('href'))
    if (link) {
      event.preventDefault()
      const href = link.getAttribute('href')
      if (href === '#') scrollTo({ top: 0 })
      else if (href.startsWith('#')) show(href.slice(1))
      else if (link.hasAttribute('download') || href.startsWith('blob:')) say({ note: 'file' })
      else if (!href.startsWith('javascript:')) say({ link: href })
      return
    }
    const button = event.composedPath().find((e) => (e.localName === 'button' || e.localName === 'input') && e.form)
    if (button?.type !== 'submit') return
    event.preventDefault()
    const { form } = button
    if (form.noValidate || button.formNoValidate || form.reportValidity())
      form.dispatchEvent(new SubmitEvent('submit', { bubbles: true, cancelable: true, submitter: button }))
  })

  addEventListener('message', ({ source, data }) => {
    if (source !== parent || !data) return
    if (typeof data.pick === 'boolean' && data.pick !== picking) {
      picking = data.pick
      below = start = area = null
      if (picking && !picked.length) draw()
    }
    if (data.alive) say({ alive: true })
    if (data.clear) choose([])
    if (Array.isArray(data.pins)) pins.set(data.pins)
    if (data.scale > 0) ({ scale } = data)
    // What was picked last belongs to a comment now.
    if (typeof data.hold === 'string' && picked.length) {
      pins.hold(data.hold, picked.at(-1))
      choose([])
    }
    // The page was made anew while the person pointed at something.
    if (Array.isArray(data.find)) {
      const found = data.find.map(again.find)
      choose([...new Set(found.filter(Boolean))], { lost: found.filter((one) => !one).length, pin: data.pin })
    }
    if (typeof data.open === 'string') {
      pins.elementOf(data.open)?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      choose([], { pin: data.open })
    }
    if (data.go) go(data.go)
    if (typeof data.show === 'string') show(data.show)
    // Shows a change at once. The app writes it into the source when the person saves it.
    const at = data.change && document.querySelector(`[data-nx="${Number(data.change.mark)}"]`)
    if (at) {
      if (typeof data.change.words === 'string' && !at.childElementCount) at.textContent = data.change.words
      for (const [key, value] of Object.entries(data.change.styles ?? {})) at.style.setProperty(key, value)
    }
  })
  // The place of the last line of this file, after which the page starts.
})(Number(/:(\d+):\d+\)?$/.exec(Error().stack)?.[1] ?? 1) - 1)
