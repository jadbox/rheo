import app from './index'

test('root', async () => {
  const res = await app.request('/')
  expect(res.status).toBe(200)
})
