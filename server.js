import { readFile } from 'node:fs/promises'
import { createServer } from 'node:http'

const files = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/styles.css', ['styles.css', 'text/css; charset=utf-8']],
  ['/app.js', ['app.js', 'text/javascript; charset=utf-8']],
  ['/position.js', ['position.js', 'text/javascript; charset=utf-8']],
  ['/legality.js', ['legality.js', 'text/javascript; charset=utf-8']],
  ['/feedback.js', ['feedback.js', 'text/javascript; charset=utf-8']],
  ['/package.json', ['package.json', 'application/json; charset=utf-8']],
])
const host = '127.0.0.1'
const port = Number(process.env.PORT ?? 4173)

createServer(async (request, response) => {
  const path = request.url.split('?')[0]
  const file = files.get(path)
  if (request.method !== 'GET' || !file) {
    response.writeHead(404).end()
    return
  }

  try {
    const content = await readFile(new URL(file[0], import.meta.url))
    response.writeHead(200, {
      'Content-Type': file[1],
      'Cache-Control': 'no-store',
      'Content-Security-Policy': "default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'",
      'X-Content-Type-Options': 'nosniff',
    }).end(content)
  } catch (error) {
    console.error(error)
    response.writeHead(500).end('Failed to read the application file.')
  }
}).listen(port, host, function () {
  console.log(`tsume-lab http://${host}:${this.address().port}`)
})
