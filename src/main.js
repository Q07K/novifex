import path from 'node:path'
import { app, BrowserWindow, Menu, session } from 'electron'
import { windowOptions } from './window-options.js'

const page = path.join(import.meta.dirname, 'index.html')

function createWindow() {
  const window = new BrowserWindow(windowOptions)
  // The shell shows one local page: no pop-ups, no navigation away from it.
  window.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
  window.webContents.on('will-navigate', (event) => event.preventDefault())
  window.loadFile(page)
}

app.whenReady().then(() => {
  session.defaultSession.setPermissionRequestHandler((_contents, _permission, allow) => allow(false))
  Menu.setApplicationMenu(null)
  createWindow()
})

app.on('window-all-closed', () => app.quit())
