import { Hono } from 'hono'

const app = new Hono()
app.get('/', (c) => c.text('root'))
app.get('/hello', (c) => c.text('hello'))
export default app
