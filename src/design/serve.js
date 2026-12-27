// Draws a diagram for the engine, which cannot do that itself, so that the model hears of its mistakes. The first
// window does it out of sight. Loaded with the app, the rest comes with the first diagram.
import { serveTools } from '../app-tools.js'

serveTools('design_', { here: () => false, run: async (_tool, { text }) => (await import('./draw.js')).draw(text) })
