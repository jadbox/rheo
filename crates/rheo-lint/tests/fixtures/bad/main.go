package main

func init() {
	rootCmd.Flags().BoolVarP(&known, "known", "k", false, "")
	_ = viper.BindPFlag("known", rootCmd.Flags().Lookup("known"))
	_ = viper.BindPFlag("debug", rootCmd.Flags().Lookup("debug"))
}
