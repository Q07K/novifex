// How the person has set up this page. It is still like that after a restart.
import { kept } from '../layout/kept.js'
import { keyOf } from '../layout/same.js'

/** `source`: kinds of files whose source is shown instead of the picture. `open`: open folders by the folder they are in.
 * `loud`: of films and sounds, from 0 to 1. */
export const place = kept('novifex-files', { width: 240, tree: true, wrap: false, source: [], open: {}, loud: 1, mute: false })

const MOST = 20
export const openIn = (folder) => place.open[keyOf(folder, '')] ?? []
export function setOpen(folder, paths) {
  const key = keyOf(folder, '')
  // The folder used last stands at the end.
  const { [key]: _, ...others } = place.open
  place.open = Object.fromEntries([...Object.entries(others), [key, paths]].slice(-MOST))
}
