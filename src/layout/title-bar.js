/**
 * What the left button of the mouse does on the title bar. `act` gets 'drag' or 'maximize'.
 * A window can move from the moment the button goes down. But Linux hears about a short tap only after the button is up,
 * and the window would follow the mouse until the next click. So there it `waits` until the mouse moves.
 */
export function titleBar(act, waits) {
  let held = false
  return {
    down({ detail }) {
      held = waits && detail !== 2
      if (!held) act(detail === 2 ? 'maximize' : 'drag')
    },
    move({ buttons }) {
      if (held && buttons & 1) act('drag')
      held = false
    },
    up: () => void (held = false),
  }
}
