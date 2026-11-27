mod common;

use common::example;

#[test]
fn torch_load_unrestricted() {
    example(
        "torch-load-unrestricted",
        r#"
import torch


def load(path, options):
    a = torch.load(path)  # want "`torch.load` without `weights_only=True` may run code the file names"
    b = torch.load(path, weights_only=False)  # want "`torch.load` with `weights_only=False` runs any code"
    c = torch.load(path, weights_only=True)
    d = torch.load(path, **options)
    return a, b, c, d
"#,
    );
}
