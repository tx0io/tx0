mod common;

use common::example;

#[test]
fn call_arguments_mismatch() {
    example(
        "call-arguments-mismatch",
        r#"
def resize(image, width, height=0, *, keep=False):
    return image, width, height, keep


def variadic(*args, **kwargs):
    return args, kwargs


def use(img, options):
    resize(img, 1, 2, 3)  # want "calling `resize`: this call passes 4 positional arguments, but the function takes 3"
    resize(img)  # want "calling `resize`: this call leaves out the required argument `width`"
    resize(img, 1, size=2)  # want "calling `resize`: the function has no parameter `size`"
    resize(img, 1, width=2)  # want "calling `resize`: `width` is given both by position and by keyword"
    resize(img, 1, keep=True)
    resize(img, width=1, height=2)
    resize(*options)
    variadic(1, 2, x=3)
"#,
    );
}
