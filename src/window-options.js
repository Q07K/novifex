// Every window must be created from these options. test/window-options.test.js guards them.
export const windowOptions = Object.freeze({
  width: 960,
  height: 640,
  // Replaced by the page's own <title>. The smoke test relies on that to know the page loaded.
  title: 'Starting',
  webPreferences: Object.freeze({
    contextIsolation: true,
    nodeIntegration: false,
    sandbox: true,
    webSecurity: true,
  }),
})
