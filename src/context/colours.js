// The colours of the parts of the context, each for light and for dark. The tokens have none for charts yet, and
// src/style.css may not hold raw values, so they stand here. The next work on design/novifex.fig should take them in.
// Whoever changes one runs test/context-colours.test.js: it asks for 3 to 1 on every ground, and that any two can be
// told apart, also by eyes that mix up red and green.
export const COLOURS = {
  /** What tells the model how to work. */
  instructions: ['#a069ef', '#a284f6'],
  /** What the person said and showed. */
  yours: ['#2150c9', '#1972e7'],
  /** What the model said, and what stands for it. */
  model: ['#1a95ae', '#2da6b9'],
  files: ['#709517', '#90a827'],
  commands: ['#904701', '#a66714'],
  /** Everything else that tools brought in. */
  work: ['#a1228c', '#af46a9'],
  /** Parts that are always small. */
  small: ['#837c75', '#b6b2ad'],
  /** What nobody can explain. */
  rest: ['#605a54', '#807b75'],
}

/** The order in the bar, which never changes, so that a colour stays in its place while the chat grows. */
const KINDS = {
  instructions: ['guide', 'canvas', 'rules', 'notes', 'tools', 'skills'],
  yours: ['said', 'pictures'],
  model: ['replies', 'thinking', 'summary'],
  files: ['files'],
  commands: ['commands'],
  work: ['design', 'browser', 'helpers', 'mcp'],
  small: ['tasks', 'reminders', 'other'],
  rest: ['rest'],
}
export const ORDER = Object.values(KINDS).flat()

/** As a style, for the elements that take their colour from `--part`. */
export function colourOf(kind) {
  const group = Object.keys(KINDS).find((name) => KINDS[name].includes(kind)) ?? 'rest'
  return { '--part': `light-dark(${COLOURS[group].join(', ')})` }
}
