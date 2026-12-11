//! The Go CLI surface: a documented `--flag` resolves to its declaration.

#[test]
fn a_go_flag_is_an_implementation() {
    let dir = std::env::temp_dir().join(format!("rheo-go-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(
        dir.join("README.md"),
        "Run `--images`, `--image-max-rows`, or `--help`.\n",
    )
    .expect("guide");
    std::fs::write(dir.join("go.mod"), "module fixture\n\ngo 1.22\n").expect("mod");
    std::fs::write(
        dir.join("main.go"),
        "package main\n\nimport \"github.com/spf13/cobra\"\n\nvar rootCmd = &cobra.Command{}\n\nfunc main() {\n\trootCmd.Flags().BoolVarP(&images, \"images\", \"\", true, \"\")\n\trootCmd.Flags().IntVar(&imageMaxRows, \"image-max-rows\", 20, \"\")\n\trootCmd.Flags().BoolVarP(&debug, \"debug\", \"\", false, \"\")\n}\n",
    )
    .expect("go");
    let surface = rheo_host::surface::surface(&dir);
    assert_eq!(surface.flags_documented, 3);
    assert_eq!(surface.flags_implemented, 3);
    assert!(surface.flags_missing.is_empty(), "{:?}", surface.flags_missing);
    assert_eq!(surface.flags_hidden, vec!["--debug".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}
