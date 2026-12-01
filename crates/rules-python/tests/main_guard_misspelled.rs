mod common;

use common::example;

#[test]
fn main_guard_misspelled() {
    example(
        "main-guard-misspelled",
        r#"
def main():
    pass


if __name__ == "main":  # want "a module run as a program is named `__main__`, never `main`"
    main()

if "_main_" == __name__:  # want "a module run as a program is named `__main__`, never `_main_`"
    main()

if __name__ == "__mian__":  # want "a module run as a program is named `__main__`, never `__mian__`"
    main()

if __name__ == "__main__":
    main()

if __name__ == "mypackage.tools":
    main()

if __name__ != "__main__":
    pass

if name == "main":
    pass
"#,
    );
}
