package main

func TestBindingAnUnknownFlag(t *testing.T) {
	_ = viper.BindPFlag("testvalue", rootCmd.Flags().Lookup("foobaz"))
}
