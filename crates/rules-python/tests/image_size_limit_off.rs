mod common;

use common::example;

#[test]
fn image_size_limit_off() {
    example(
        "image-size-limit-off",
        r#"
import PIL.Image
from PIL import Image

Image.MAX_IMAGE_PIXELS = None  # want "with no pixel limit, a small image file can make Pillow decode billions of pixels"
PIL.Image.MAX_IMAGE_PIXELS = None  # want "with no pixel limit"
Image.MAX_IMAGE_PIXELS = 300_000_000
settings.MAX_IMAGE_PIXELS = None
"#,
    );
}
