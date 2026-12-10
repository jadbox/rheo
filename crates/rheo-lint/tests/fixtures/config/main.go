package main

const defaultConfig = `# show all files
all: false
`

func init() {
	viper.SetDefault("all", true)
}
