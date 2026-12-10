import { Hono } from 'hono'
import { readFileSync } from 'node:fs'

const app = new Hono()
app.get('/clock', (c) => c.text(String(Date.now())))
app.get('/files', (c) => c.text(readFileSync('x', 'utf8')))
app.get('/db', (c) => c.text(String(db.query('select 1'))))
export default app
