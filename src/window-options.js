// Every window must be created from these options. test/window-options.test.js guards them.
export const windowOptions = Object.freeze({
  width: 960,
  height: 640,
  title: 'Novifex',
  webPreferences: Object.freeze({
    contextIsolation: true,
    nodeIntegration: false,
    sandbox: true,
    webSecurity: true,
  }),
})
