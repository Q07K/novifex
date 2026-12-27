// How much a chat has changed in its folder, for the bar above it.
import { inject, onScopeDispose, ref, watch } from 'vue'
import { ask, on } from '../engine.js'
import { oneByOne } from '../one-by-one.js'
import { whenBack } from '../review/again.js'
import { isInWork } from './status.js'

/** { files, added, removed } in a ref, or null if nothing is changed or nobody knows it. `card` is a getter. */
export function useSum(card) {
  const tab = inject('tab')
  const sum = ref(null)
  // Someone may go to another tab before its turn comes.
  const read = oneByOne(async () => {
    if (!tab.shown) return
    const found = card().gone ? null : await ask('work', 'sum', { chat: card().id }).catch(() => null)
    sum.value = found?.files ? found : null
  })
  read()
  whenBack(read)
  onScopeDispose(on('changed', ({ chat }) => chat === card().id && read()))
  // The engine does not tell of what another program changes, so the end of its work counts, too. Two sources, or every new card would
  // count as a change.
  watch([() => isInWork(card()), () => card().gone], ([works]) => works || read())
  return sum
}
