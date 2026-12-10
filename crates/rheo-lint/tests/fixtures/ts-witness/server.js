import routes from './routes/tiles.js'

const app = { register() {} }
app.register(routes)
app.listen({ port: 3000 })
