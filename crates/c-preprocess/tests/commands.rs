//! Command lines of `compile_commands.json`, split as the shell of the system that wrote
//! them would.

use tx0_c_preprocess::{read_compile_commands, split_command, split_windows_command};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| (*w).to_owned()).collect()
}

#[test]
fn posix_command_lines_follow_the_shell() {
    assert_eq!(split_command("cc -c  a.c\t-o a.o"), words(&["cc", "-c", "a.c", "-o", "a.o"]));
    assert_eq!(split_command("cc '-DNAME=\"x y\"' a.c"), words(&["cc", "-DNAME=\"x y\"", "a.c"]));
    assert_eq!(split_command(r#"cc "-DA=\"q\" \$ \` \\ \n" b"#), words(&["cc", r#"-DA="q" $ ` \ \n"#, "b"]));
    assert_eq!(
        split_command("cc -I/a\\ b c\\\nd"),
        words(&["cc", "-I/a b", "cd"]),
        "escaped space and a line joined"
    );
    assert_eq!(split_command("cc '' \"\" x"), words(&["cc", "", "", "x"]), "empty quoted words are words");
    assert_eq!(split_command("cc 'open"), words(&["cc", "open"]), "an open quote ends with the line");
    assert_eq!(split_command("cc \"x\\"), words(&["cc", "x\\"]));
    assert_eq!(split_command("x\\"), words(&["x"]));
    assert!(split_command("  \t ").is_empty());
}

#[test]
fn windows_command_lines_keep_backslashes_in_paths() {
    assert_eq!(
        split_windows_command(
            r"C:\PROGRA~1\LLVM\bin\clang-cl.exe /nologo -IC:\src\include /Fo C:\b\a.obj -c C:\src\a.c"
        ),
        words(&[
            r"C:\PROGRA~1\LLVM\bin\clang-cl.exe",
            "/nologo",
            r"-IC:\src\include",
            "/Fo",
            r"C:\b\a.obj",
            "-c",
            r"C:\src\a.c"
        ])
    );
    assert_eq!(
        split_windows_command(r#"cl "/IC:\Program Files\x" /DMSG=\"hi\" "C:\dir\\" next"#),
        words(&["cl", r"/IC:\Program Files\x", r#"/DMSG="hi""#, r"C:\dir\", "next"]),
        "quotes group, \\\" is a quote, and an even run of backslashes before a quote halves"
    );
    assert_eq!(split_windows_command(r#"a\\\"b "c""d" e"#), words(&[r#"a\"b"#, r#"c"d"#, "e"]));
    assert_eq!(split_windows_command(r#"x "" y"#), words(&["x", "", "y"]));
    assert_eq!(split_windows_command("cl \"open quote"), words(&["cl", "open quote"]));
    assert_eq!(split_windows_command(r"trailing\\"), words(&[r"trailing\\"]));
}

#[test]
fn compile_commands_are_read_with_the_rules_of_this_system() {
    let text = r#"[
        {"directory": "/w", "file": "a.c", "command": "cc -I\\inc -c a.c"},
        {"directory": "/w", "file": "b.c", "arguments": ["cc", "-I\\inc", "-c", "b.c"]}
    ]"#;
    let commands = read_compile_commands(text).unwrap();
    assert_eq!(commands.len(), 2);
    // An argument list is taken as it is; a command string as the system splits it.
    assert_eq!(commands[1].arguments, words(&["cc", r"-I\inc", "-c", "b.c"]));
    let include = if cfg!(windows) { r"-I\inc" } else { "-Iinc" };
    assert_eq!(commands[0].arguments, words(&["cc", include, "-c", "a.c"]));
    assert_eq!(commands[0].path(), std::path::Path::new("/w").join("a.c"));

    assert!(read_compile_commands("{}").unwrap_err().contains("not an array"));
    assert!(
        read_compile_commands(r#"[{"file": "a.c", "command": "cc"}]"#).unwrap_err().contains("no directory")
    );
    assert!(
        read_compile_commands(r#"[{"directory": "/", "command": "cc"}]"#).unwrap_err().contains("no file")
    );
    let neither = read_compile_commands(r#"[{"directory": "/", "file": "a.c"}]"#).unwrap_err();
    assert!(neither.contains("neither arguments nor command"), "{neither}");
}

mod msvc {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use tx0_c_preprocess::{CommandMacro, CompileCommand, Config, Profile};

    fn config(arguments: &[&str], file: &str) -> Config {
        let command = CompileCommand {
            directory: PathBuf::from("/build"),
            file: PathBuf::from(file),
            arguments: arguments.iter().map(|a| (*a).to_owned()).collect(),
        };
        Config::from_command(Arc::new(Profile::gcc()), &command)
    }

    fn defines(config: &Config) -> Vec<String> {
        config
            .macros
            .iter()
            .map(|m| match m {
                CommandMacro::Define(d) => format!("+{d}"),
                CommandMacro::Undef(u) => format!("-{u}"),
                other => format!("{other:?}"),
            })
            .collect()
    }

    /// An entry as `CMake` writes it for the Visual Studio compiler, with an absolute include
    /// directory in a form every system takes as absolute.
    #[test]
    fn cl_options_give_directories_macros_and_forced_includes() {
        let config = config(
            &[
                r"C:\Program Files\Microsoft Visual Studio\VC\bin\Hostx64\x64\CL.EXE",
                "/nologo",
                "/TP",
                "-DWIN32",
                "/D_WINDOWS",
                "/D",
                "VERSION=2",
                "/DFLAG#1",
                "/UNDEBUG",
                "/Iinclude",
                "/I",
                "/abs/dir",
                "-Ithird",
                "/external:Ivendor",
                "/external:I",
                "sdk",
                "/FIpch.h",
                "/std:c++17",
                "/EHsc",
                "/W4",
                "/Fo",
                "obj\\a.obj",
                "/c",
                "src\\a.cpp",
            ],
            "src/a.cpp",
        );
        assert_eq!(defines(&config), ["+WIN32", "+_WINDOWS", "+VERSION=2", "+FLAG=1", "-NDEBUG"]);
        assert_eq!(
            config.include_dirs,
            [
                Path::new("/build/include").to_path_buf(),
                PathBuf::from("/abs/dir"),
                Path::new("/build/third").to_path_buf()
            ]
        );
        assert_eq!(
            config.system_dirs,
            [Path::new("/build/vendor").to_path_buf(), Path::new("/build/sdk").to_path_buf()]
        );
        assert_eq!(config.forced_includes, [PathBuf::from("pch.h")]);
        assert!(config.is_cplusplus(), "/std:c++17 and /TP make it C++: {:?}", config.flags);
    }

    #[test]
    fn clang_cl_is_read_alike_and_tc_makes_c() {
        let config = config(&["/usr/bin/clang-cl", "/TC", "/Iinc", "/DX", "a.cpp"], "a.cpp");
        assert_eq!(defines(&config), ["+X"]);
        assert_eq!(config.include_dirs, [Path::new("/build/inc").to_path_buf()]);
        assert!(!config.is_cplusplus(), "/TC makes even a .cpp file C");
    }

    /// Other drivers keep reading GNU options only: `/I…` there is a path, not an option.
    #[test]
    fn other_drivers_do_not_read_slash_options() {
        let config = config(&["/usr/bin/cc", "/Iinclude", "/DX", "-Ireal", "-DY", "a.c"], "a.c");
        assert_eq!(defines(&config), ["+Y"]);
        assert_eq!(config.include_dirs, [Path::new("/build/real").to_path_buf()]);
        let named_like = config_named("clang-cl-wrapper");
        assert!(named_like.include_dirs.is_empty());
    }

    fn config_named(driver: &str) -> Config {
        config(&[driver, "/Iinc", "a.c"], "a.c")
    }
}
