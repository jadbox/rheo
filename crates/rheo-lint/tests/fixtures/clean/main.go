package main

func init() {
	rootCmd.Flags().StringVar(&style, "style", "auto", "")
	_ = viper.BindPFlag("style", rootCmd.Flags().Lookup("style"))
}
