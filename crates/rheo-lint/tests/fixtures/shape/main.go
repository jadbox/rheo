package main

func init() {
	config.Set("alpha", false)
	config.Set("beta", false)
	_ = config.Get("alpha")
	_ = config.Get("beta")
	_ = config.Get("missing")
}
