import { createServer } from 'node:http'
import { DatabaseSync } from 'node:sqlite'

const db = new DatabaseSync(process.env.STATE_DB ?? ':memory:')
db.exec('CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, text TEXT)')
db.exec("INSERT INTO notes (text) VALUES ('hello')")

const app = { routes: {} }
app.get = (path, run) => { app.routes[path] = run }
app.get('/api/notes', () => db.prepare('SELECT text FROM notes').all())

const port = Number(process.env.PORT ?? 8787)
createServer((req, res) => {
  const run = app.routes[req.url]
  if (!run) { res.statusCode = 404; return res.end('not found') }
  res.setHeader('content-type', 'application/json')
  res.end(JSON.stringify(run()))
}).listen(port)
