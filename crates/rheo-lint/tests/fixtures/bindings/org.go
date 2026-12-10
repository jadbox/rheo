package cmd

var orgCmd = &cobra.Command{}
var token string

func init() {
	orgCmd.Flags().StringVarP(&token, "token", "t", "", "org token")
	viper.BindPFlag("token", orgCmd.Flags().Lookup("token"))
	viper.BindEnv("token", "GH_TOKEN")
}
