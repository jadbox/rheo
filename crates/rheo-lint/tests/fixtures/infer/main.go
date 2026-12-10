package main

func init() {
	rootCmd.Flags().BoolVarP(&known, "known", "k", false, "")
	rootCmd.Flags().StringVar(&style, "style", "auto", "")
	rootCmd.Flags().BoolVarP(&preserveNewLines, "preserve-new-lines", "n", false, "")
	_ = viper.BindPFlag("known", rootCmd.Flags().Lookup("known"))
	_ = viper.BindPFlag("style", rootCmd.Flags().Lookup("style"))
	_ = viper.BindPFlag("preserveNewLines", rootCmd.Flags().Lookup("preserve-new-lines"))
	_ = viper.BindPFlag("debug", rootCmd.Flags().Lookup("debug"))
}
