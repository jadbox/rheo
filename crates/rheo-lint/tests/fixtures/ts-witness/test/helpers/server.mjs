export async function startServer(_t) {
  return { request: async () => ({ status: 200, body: { id: 1 } }) }
}
