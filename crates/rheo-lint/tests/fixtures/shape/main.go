package main

func init() {
	config.Set(&alpha, "alpha", false)
	config.Set(&beta, "beta", false)
	_ = config.Get("alpha")
	_ = config.Get("beta")
	_ = config.Get("missing")
}
