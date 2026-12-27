// Opens files from anywhere in the app. What they look like is in Files.vue.
import { open } from '../layout/layout.js'

/**
 * Shows a file of the folder beside what is there, at a line if there is one. `alone` gives it a tab of its own.
 * Each call puts a new object into the tab, so the same line again scrolls there again.
 */
export const showFile = ({ folder, path, line = 0, chat, alone }, how = { where: 'side' }) =>
  open({ pane: 'files', folder, path, line, ...(chat && { chat }), ...(alone && { alone }) }, how)
