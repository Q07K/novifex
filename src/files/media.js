// Films and sounds. The engine reads them in pieces, and they play once all of them are here.
import { ask } from '../engine.js'
import { stampOf } from './content.js'

/** In bytes. All of it is held in memory, and the person waits for it. */
export const MOST = 500 * 1024 ** 2

function toBytes(base64) {
  const text = atob(base64)
  const bytes = new Uint8Array(text.length)
  for (let n = 0; n < text.length; n++) bytes[n] = text.charCodeAt(n)
  return bytes
}

/**
 * The whole file as a Blob, or null if nobody wants it any more. `content` is what `contentOf` gave. `told(part)` hears how
 * much is here, from 0 to 1, and says whether to go on. Fails with `turned` set if the file changes meanwhile.
 */
export async function filmOf(folder, content, told) {
  const pieces = []
  for (let from = 0; from < content.size; ) {
    const piece = await ask('files', 'piece', { folder, path: content.path, from })
    if (stampOf(piece) !== stampOf(content) || !piece.base64) throw Object.assign(Error(), { turned: true })
    const bytes = toBytes(piece.base64)
    pieces.push(bytes)
    from += bytes.length
    if (!told(from / content.size)) return null
  }
  return new Blob(pieces, { type: content.what.media.kind })
}
