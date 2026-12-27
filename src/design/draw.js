import { h, render } from 'vue'
import Frame from './Frame.vue'
import { toPage } from './page.js'

/** The engine waits for less than this. */
const LONGEST = 10_000

/** What is wrong with the diagram, or "" if it can be drawn. */
export async function draw(text) {
  const page = await toPage('mermaid', text)
  const place = document.createElement('div')
  // Mermaid measures its texts, so the place needs a real size.
  Object.assign(place.style, { position: 'fixed', inset: '0 auto auto 0', width: '800px', height: '600px', visibility: 'hidden', pointerEvents: 'none' })
  place.inert = true
  document.body.append(place)
  try {
    return await new Promise((done, fail) => {
      setTimeout(() => fail(Error('Nothing was drawn.')), LONGEST)
      const onSaid = ({ drawn, problem }) => (drawn ? done('') : problem && done(problem))
      render(h(Frame, { page, title: '', onSaid }), place)
    })
  } finally {
    render(null, place)
    place.remove()
  }
}
