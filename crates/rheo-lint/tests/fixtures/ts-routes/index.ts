import { Hono } from 'hono'

const app = new Hono()
app.get('/', (c) => c.text('root'))
app.get('/hello', (c) => c.text('hello'))
app.get('/missing', (c) => c.text('missing', 404))
app.get('/boom', () => {
  throw new Error('boom')
})
export default app
