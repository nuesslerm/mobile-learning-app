//! Pictures compared pixel by pixel: a state's crop out of a sheet or a screen shot, its texts painted over as blocks, and how
//! many pixels of two pictures differ.
use harness_core::golden::{self, Image, Tolerance};
use serde_json::Value;

/// Four JSON numbers, or nothing when one of them is not a number.
pub(crate) fn numbers(of: [&Value; 4]) -> Option<[f64; 4]> {
    Some([of[0].as_f64()?, of[1].as_f64()?, of[2].as_f64()?, of[3].as_f64()?])
}

/// A box of four numbers as whole pixels at a scale, or nothing when one of them is not a number.
pub(crate) fn pixels(of: [&Value; 4], scale: f64) -> Option<[usize; 4]> {
    numbers(of).map(|all| all.map(|value| (value * scale).round().max(0.0) as usize))
}

/// The part of an image a box covers, clipped to the image.
pub(crate) fn crop(image: &Image, [x, y, width, height]: [usize; 4]) -> Image {
    let (x, y) = (x.min(image.width), y.min(image.height));
    let (width, height) = (width.min(image.width - x), height.min(image.height - y));
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in y..y + height {
        let start = (row * image.width + x) * 4;
        rgba.extend_from_slice(&image.rgba[start..start + width * 4]);
    }
    Image { width, height, rgba }
}

/// A text's box and colour, in pixels of the picture it is in.
pub(crate) type Block = ([usize; 4], [u8; 3]);

/// `#f5f5f7` as its three bytes; black when it is not a colour.
pub(crate) fn rgb(hex: &Value) -> [u8; 3] {
    let digits = hex.as_str().unwrap_or_default().trim_start_matches('#');
    let part = |at: usize| digits.get(at..at + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok()).unwrap_or(0);
    [part(0), part(2), part(4)]
}

/// A box from its left, top, width and height at a scale, each edge on the nearest pixel so neighbours still meet.
pub(crate) fn block([x, y, width, height]: [f64; 4], scale: f64, colour: [u8; 3]) -> Block {
    let edge = |v: f64| (v * scale).round().max(0.0) as usize;
    ([edge(x), edge(y), edge(x + width) - edge(x), edge(y + height) - edge(y)], colour)
}

/// Every text of a captured tree as a block, in device pixels from the element's corner. Figma keeps a text's box on
/// whole points, so the web's box grows to whole points the same way before it is scaled.
pub(crate) fn web_blocks(layer: &Value, dpr: f64, into: &mut Vec<Block>) {
    if layer["type"] == "text" {
        let whole = |side: f64| (side - 0.01).ceil();
        let at = numbers([&layer["x"], &layer["y"], &layer["width"], &layer["height"]]);
        into.extend(at.map(|[x, y, width, height]| block([x, y, whole(width), whole(height)], dpr, rgb(&layer["fill"]["hex"]))));
    }
    for child in layer["children"].as_array().into_iter().flatten() {
        web_blocks(child, dpr, into);
    }
}

/// The picture with each block painted over it, clipped to the picture.
pub(crate) fn blocked(image: &Image, blocks: &[Block]) -> Image {
    let mut out = image.clone();
    for &([x, y, width, height], [r, g, b]) in blocks {
        for row in y.min(out.height)..(y + height).min(out.height) {
            for column in x.min(out.width)..(x + width).min(out.width) {
                let at = (row * out.width + column) * 4;
                out.rgba[at..at + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    out
}

/// How many pixels differ between two pictures, and the canvas they were compared on.
pub(crate) fn differing(figma: &Image, web: &Image) -> (usize, usize, usize) {
    let (mask, width, height) = golden::compare(figma, web, &Tolerance::default());
    (mask.iter().filter(|differs| **differs).count(), width, height)
}

/// A picture a whole number of times as large as `width` by `height`, each block of device pixels averaged into its
/// one point; any other picture as it is. So the count does not hang on who scaled the screen shot down, or how.
pub(crate) fn averaged(image: Image, width: usize, height: usize) -> Image {
    let times = image.width / width.max(1);
    if times < 2 || image.width != width * times || image.height != height * times {
        return image;
    }
    let block = |x: usize, y: usize, channel: usize| {
        let sum: usize = (0..times * times).map(|n| usize::from(image.rgba[((y * times + n / times) * image.width + x * times + n % times) * 4 + channel])).sum();
        ((sum + times * times / 2) / (times * times)) as u8
    };
    let rgba = (0..width * height * 4).map(|at| block(at / 4 % width, at / 4 / width, at % 4)).collect();
    Image { width, height, rgba }
}
