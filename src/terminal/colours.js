// The colours of the terminal. Ground, text and selection come from the tokens. Programs name 16 more, and the tokens have
// none for them, so they stand here for now. The next redesign should take them into the tokens.
// Text that a program puts on another ground is made readable by xterm (`minimumContrastRatio`).

/** On a light ground, "white" is itself a ground for text, and on a dark one "black" is. All the others are for text. */
export const COLOURS = {
  light: {
    black: '#3a3531', red: '#b3261e', green: '#176b39', yellow: '#7f5000', blue: '#2a5b9e', magenta: '#8a3a86', cyan: '#0f6a74', white: '#dfdcd9',
    brightBlack: '#6b655f', brightRed: '#c93a2f', brightGreen: '#1f7a43', brightYellow: '#8f5c00', brightBlue: '#2f6cc0', brightMagenta: '#a24a9d', brightCyan: '#11757f', brightWhite: '#fdfbfa',
  },
  dark: {
    black: '#3a3733', red: '#f28b82', green: '#62cd8b', yellow: '#e5b454', blue: '#8ab4e8', magenta: '#d6a0dc', cyan: '#6cc7d1', white: '#d5d2ce',
    brightBlack: '#98928c', brightRed: '#ffaaa3', brightGreen: '#8ce0aa', brightYellow: '#f3cc7e', brightBlue: '#b0cff5', brightMagenta: '#e6bfea', brightCyan: '#97dde4', brightWhite: '#ffffff',
  },
}

const system = () => matchMedia('(prefers-color-scheme: dark)')

/** The value of --color-<name> as #rrggbb. A canvas and a style tag of xterm know no variables. */
function valueOf(name) {
  const probe = document.createElement('i')
  probe.style.color = `var(--color-${name})`
  document.body.append(probe)
  const parts = getComputedStyle(probe).color.match(/\d+/g).slice(0, 3)
  probe.remove()
  return `#${parts.map((part) => Number(part).toString(16).padStart(2, '0')).join('')}`
}

/** The theme of xterm for the colours that the app shows now. */
export function themeNow() {
  const mode = document.documentElement.dataset.theme || (system().matches ? 'dark' : 'light')
  const [canvas, text, selection, border, edge] = ['canvas', 'text', 'text-selection', 'border', 'border-control'].map(valueOf)
  return {
    ...COLOURS[mode],
    background: canvas,
    foreground: text,
    cursor: text,
    cursorAccent: canvas,
    selectionBackground: selection,
    scrollbarSliderBackground: border,
    scrollbarSliderHoverBackground: edge,
    scrollbarSliderActiveBackground: edge,
  }
}

/** How the search marks what it finds. */
export function marksNow() {
  const [found, now, edge, strong] = ['selected', 'text-selection', 'border-control', 'focus'].map(valueOf)
  return { matchBackground: found, matchBorder: edge, matchOverviewRuler: edge, activeMatchBackground: now, activeMatchBorder: strong, activeMatchColorOverviewRuler: strong }
}

/** Calls `run` when the app or the system goes from light to dark or back. Answers a function that ends this. */
export function onTheme(run) {
  const watcher = new MutationObserver(run)
  watcher.observe(document.documentElement, { attributeFilter: ['data-theme'] })
  const query = system()
  query.addEventListener('change', run)
  return () => (watcher.disconnect(), query.removeEventListener('change', run))
}
