package main

import "os"

var configFile string

const defaultConfig = "style: auto\n"

var configCmd = &cobra.Command{
	Use: "config",
	RunE: func(*cobra.Command, []string) error {
		return ensureConfigFile()
	},
}

func ensureConfigFile() error {
	f, err := os.Create(configFile)
	if err != nil {
		return err
	}
	defer func() { _ = f.Close() }()
	_, err = f.WriteString(defaultConfig)
	return err
}
