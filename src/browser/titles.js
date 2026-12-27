// The titles of the web pages in this window, by address. They are not kept with the tabs, because a page may change its
// title every second.
import { reactive } from 'vue'

/** The start of a title says enough. A page decides how long it is. */
const LONGEST = 200
const titles = reactive(new Map())

export const titleOf = (url) => titles.get(url) ?? ''
export const nameUrl = (url, title) => (title ? titles.set(url, title.slice(0, LONGEST)) : titles.delete(url))
