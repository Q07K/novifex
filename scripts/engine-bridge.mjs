// "npm run dev" shows the app in an ordinary browser. This plugin starts the real engine and carries its lines,
// as the Rust part of the app does.
import { spawn } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'

const HEADER = 'x-novifex'

function engineFile() {
  const name = process.platform === 'win32' ? 'novifex.exe' : 'novifex'
  const found = [process.env.NOVIFEX_ENGINE, ...['debug', 'release'].map((kind) => join('src-tauri/target', kind, name))]
    .find((path) => path && existsSync(path))
  if (!found) throw Error('Build the engine first: npm run engine')
  return found
}

export function engineBridge() {
  return {
    name: 'novifex-engine-bridge',
    apply: 'serve',
    configureServer(server) {
      const home = process.env.NOVIFEX_HOME || join(process.cwd(), '.dev-home')
      const env = { ...process.env, NOVIFEX_HOME: home }
      // Windows locks a running program. With a copy, the engine can be built again meanwhile.
      const copy = join(home, process.platform === 'win32' ? 'engine.exe' : 'engine')
      mkdirSync(home, { recursive: true })
      copyFileSync(engineFile(), copy)
      const engine = spawn(copy, ['serve'], { env, stdio: ['pipe', 'pipe', 'inherit'], windowsHide: true })
      const watchers = new Set()
      createInterface({ input: engine.stdout }).on('line', (line) => watchers.forEach((w) => w.write(`data: ${line}\n\n`)))
      engine.on('exit', (code) => server.config.logger.error(`The engine ended with ${code}. Restart "npm run dev".`))
      server.httpServer?.on('close', () => engine.stdin.end())

      server.middlewares.use('/engine/notes', (request, response) => {
        response.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' })
        response.write(': hello\n\n')
        watchers.add(response)
        request.on('close', () => watchers.delete(response))
      })
      server.middlewares.use('/engine/orders', (request, response) => {
        // Orders can run commands. Another web page cannot send this header without our permission, so it stays out.
        if (request.method !== 'POST' || request.headers[HEADER] !== '1') return response.writeHead(403).end()
        let body = ''
        request.setEncoding('utf8').on('data', (part) => (body += part)).on('end', () => {
          engine.stdin.write(JSON.stringify(JSON.parse(body)) + '\n')
          response.writeHead(204).end()
        })
      })
    },
  }
}
