package main

var rootCmd = &cobra.Command{
	Use: "app",
}

var configCmd = &cobra.Command{
	Use: "config",
}

var manCmd = &cobra.Command{
	Use:    "man",
	Hidden: true,
}
