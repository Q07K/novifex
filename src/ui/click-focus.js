// In WebKit, a click does not give the keyboard to a button, a box to tick or a link. The other engines do, and the app
// counts on it: the next key goes to what was clicked, and a window that closes gives the keyboard back to its button.

const CONTROL = 'a[href], button, input, select, summary, textarea, [tabindex]'
const PASSED_OVER = 'a[href], button, select, input:is([type=button], [type=checkbox], [type=color], [type=file], [type=radio], [type=range], [type=submit])'

const passedOver = (control) => control?.matches(PASSED_OVER) && !control.matches(':disabled')
const focus = (control) => control !== document.activeElement && control.isConnected && control.focus({ preventScroll: true, focusVisible: false })

export function focusOnClick() {
  if (!/AppleWebKit\/(?!.*Chrom)/.test(navigator.userAgent)) return
  addEventListener('mousedown', (event) => {
    const control = event.target.closest?.(CONTROL)
    if (event.defaultPrevented || !passedOver(control)) return
    // The engine would now take the keyboard away again. But without its part, nothing can be dragged and no list opens.
    if (control.matches('select, a, input[type=range]') || event.target.closest('[draggable=true]')) return void setTimeout(focus, 0, control)
    focus(control)
    event.preventDefault()
  })
  addEventListener('click', (event) => {
    const control = event.target.closest?.('label')?.control
    if (!event.defaultPrevented && passedOver(control)) focus(control)
  })
}
