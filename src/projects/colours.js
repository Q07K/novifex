// The colours a person can give to a project. Its tabs, the bar below them and its name in the list wear them.

/**
 * [light, dark]. The ground of a tab that nobody touches is also that of the bar, so the two are one. `hover` is a step stronger.
 * `chosen` (one of several that go together) is as strong as that, and `both` (chosen and under the mouse) one more. `ink` is for the name of the project, `dot` for the button in the
 * palette, with an `edge` where the dot alone would be hard to see, and a `tick` on it.
 */
export const COLOURS = {
  blue: { ground: ['#e0efff', '#162330'], hover: ['#bdddff', '#1c2d3f'], chosen: ['#bdddff', '#1c2d3f'], both: ['#a8d2ff', '#233a51'], ink: ['#004f8b', '#97c9fd'], dot: ['#428fd9', '#549de5'] },
  teal: { ground: ['#d3f4f7', '#0e2628'], hover: ['#a1e7ed', '#0e3134'], chosen: ['#a1e7ed', '#0e3134'], both: ['#87dfe5', '#104043'], ink: ['#01585e', '#78d6dd'], dot: ['#089da6', '#0eadb6'] },
  green: { ground: ['#dcf4e2', '#16261a'], hover: ['#b7e7c3', '#1b3121'], chosen: ['#b7e7c3', '#1b3121'], both: ['#a4deb3', '#233f2b'], ink: ['#005d2c', '#98d5a8'], dot: ['#3da160', '#51af6f'] },
  yellow: { ground: ['#fbf3c9', '#252211'], hover: ['#f4e38f', '#312c13'], chosen: ['#f4e38f', '#312c13'], both: ['#edd872', '#3f3818'], ink: ['#605202', '#d3c580'], dot: ['#d9bd1c', '#ae9823'], edge: ['#938010', '#ae9823'], tick: ['#211e1b', '#171614'] },
  orange: { ground: ['#ffe8d7', '#2c1e13'], hover: ['#ffcea8', '#3a2616'], chosen: ['#ffcea8', '#3a2616'], both: ['#ffbe8a', '#4b321c'], ink: ['#733e01', '#f0b788'], dot: ['#d57703', '#d2833b'] },
  red: { ground: ['#fee6e6', '#2f1c1c'], hover: ['#fecbca', '#3d2323'], chosen: ['#fecbca', '#3d2323'], both: ['#ffb5b4', '#4f2d2d'], ink: ['#891426', '#f9adac'], dot: ['#da404e', '#dd7577'] },
  pink: { ground: ['#fee4f6', '#2b1c27'], hover: ['#fcc8eb', '#382332'], chosen: ['#fcc8eb', '#382332'], both: ['#f5b7e2', '#492e41'], ink: ['#7a2667', '#ebaed9'], dot: ['#d25cb5', '#cb77b4'] },
  purple: { ground: ['#eee9ff', '#231f2e'], hover: ['#dcd1fe', '#2d273d'], chosen: ['#dcd1fe', '#2d273d'], both: ['#d2c3ff', '#3a324f'], ink: ['#543a88', '#c9b9f8'], dot: ['#9378d3', '#a086df'] },
}
/** On a dot. */
export const TICK = ['#ffffff', '#171614']
const css = ([light, dark]) => `light-dark(${light}, ${dark})`

/**
 * For the `style` of a tab, of a page or of a row: `--tint` is the ground, `--tint-hover`, `--tint-chosen` and `--tint-both` its steps,
 * `--tint-picked` a switch that is on (in the dark the hover step would hardly show) and `--tint-ink` the name of the project.
 * Whatever has no colour gets the greys of the app.
 */
export function tint(colour) {
  const own = Object.hasOwn(COLOURS, colour) ? COLOURS[colour] : null
  const steps = own
    ? { '': css(own.ground), '-hover': css(own.hover), '-chosen': css(own.chosen), '-both': css(own.both), '-picked': css([own.hover[0], own.both[1]]), '-ink': css(own.ink) }
    : { '': 'var(--color-canvas)', '-hover': 'var(--color-active)', '-chosen': 'var(--color-canvas)', '-both': 'var(--color-active)', '-picked': 'var(--color-selected)', '-ink': 'var(--color-text-muted)' }
  return Object.fromEntries(Object.entries(steps).map(([step, value]) => [`--tint${step}`, value]))
}

/** For the `style` of a button in the palette. */
export function dotOf(colour) {
  const { dot, edge = dot, tick = TICK } = COLOURS[colour]
  return { '--dot': css(dot), '--dot-edge': css(edge), '--dot-tick': css(tick) }
}
