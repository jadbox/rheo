package cmd

var repoCmd = &cobra.Command{}

func init() {
	repoCmd.Flags().StringVarP(&token, "token", "t", "", "repo token")
	viper.BindPFlag("token", orgCmd.Flags().Lookup("token"))
	viper.BindEnv("token", "GH_TOKEN")
}

func runRepo() {
	_ = viper.GetString("token")
}
