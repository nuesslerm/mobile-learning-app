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

/// A text's box in device pixels, before its edges are put on whole pixels, and its colour.
pub(crate) type Placed = ([f64; 4], [u8; 3]);

/// Every text of a captured tree, in device pixels from the element's corner. Figma keeps a one-line text's box on whole
/// points, so the web's box grows to whole points the same way: away from the edge its alignment keeps, so on both sides
/// of a centred text. A field's text is drawn in the field's box as it is, and a wrapped text in the page's box.
pub(crate) fn web_texts(layer: &Value, dpr: f64, into: &mut Vec<Placed>) {
    if layer["type"] == "text" {
        let as_it_is = layer["field"] == true || layer["lines"].as_u64().unwrap_or(1) > 1;
        let whole = |side: f64| if as_it_is { side } else { (side - 0.01).ceil() };
        let kept = match layer["align"].as_str() {
            Some("center") => 0.5,
            Some("right" | "end") => 1.0,
            _ => 0.0,
        };
        let at = numbers([&layer["x"], &layer["y"], &layer["width"], &layer["height"]]);
        into.extend(at.map(|[x, y, width, height]| ([x - (whole(width) - width) * kept, y, whole(width), whole(height)].map(|side| side * dpr), rgb(&layer["fill"]["hex"]))));
    }
    for child in layer["children"].as_array().into_iter().flatten() {
        web_texts(child, dpr, into);
    }
}

/// The web's texts and Figma's as blocks. Half a device pixel is nothing a block can show: where both hold as many
/// texts, a web text whose corner is within half a pixel of its Figma text's stands on that one's pixel.
pub(crate) fn blocks(web: &[Placed], figma: &[Placed]) -> (Vec<Block>, Vec<Block>) {
    let whole = |(at, colour): &Placed| block(*at, 1.0, *colour);
    let near = |at: usize| web.len() == figma.len() && (0..2).all(|side| (web[at].0[side] - figma[at].0[side]).abs() <= 0.5);
    let on_web = web.iter().enumerate().map(|(at, placed)| {
        let ([_, _, width, height], [x, y, ..]) = (placed.0, if near(at) { figma[at].0 } else { placed.0 });
        block([x, y, width, height], 1.0, placed.1)
    });
    (on_web.collect(), figma.iter().map(whole).collect())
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn given_one_line_aligned_three_ways_and_a_fields_text_when_they_become_blocks_then_a_line_grows_to_whole_points_away_from_the_edge_it_keeps_and_the_field_keeps_its_box() {
        // Given a line 54.17 points wide that starts 14 points in, set to the left, centred and to the right, and a field's text
        let line = |align: &str, field: bool| json!({ "type": "text", "x": 14, "y": 0, "width": 54.17, "height": 17.67, "align": align, "field": field, "fill": { "hex": "#f5f5f7" } });
        let tree = json!({ "type": "frame", "children": [line("start", false), line("center", false), line("right", false), line("center", true)] });

        // When its texts become blocks at three device pixels a point, beside no text of Figma's
        let mut texts = Vec::new();
        web_texts(&tree, 3.0, &mut texts);
        let (on_web, _) = blocks(&texts, &[]);

        // Then each is 55 points wide: grown to the right, on both sides, to the left, and 18 tall; the field's text is as large as the page has it
        let placed: Vec<[usize; 3]> = on_web.iter().map(|([x, _, width, height], _)| [*x, *width, *height]).collect();
        assert_eq!(placed, [[42, 165, 54], [41, 165, 54], [40, 165, 54], [42, 163, 53]]);
    }

    #[test]
    fn given_a_wrapped_text_set_to_the_right_when_it_becomes_a_block_then_it_keeps_the_box_the_page_gave_it() {
        // Given three line numbers set to the right in a box 7.23 points wide and 47.67 tall, 9 points in
        let tree = json!({ "type": "text", "x": 9, "y": 42.67, "width": 7.23, "height": 47.67, "lines": 3, "align": "right", "fill": { "hex": "#898989" } });

        // When it becomes a block at three device pixels a point
        let mut texts = Vec::new();
        web_texts(&tree, 3.0, &mut texts);
        let (on_web, _) = blocks(&texts, &[]);

        // Then the block is the page's box on whole device pixels, not grown to whole points
        assert_eq!(on_web[0].0, [27, 128, 22, 143]);
    }

    #[test]
    fn given_a_web_text_within_half_a_pixel_of_figmas_and_one_farther_off_when_blocked_then_only_the_near_one_stands_on_figmas_pixel() {
        // Given two web texts, 0.15 and 0.6 of a device pixel left of the Figma texts they are drawn as
        let white = [255, 255, 255];
        let web = [([20.35, 9.0, 153.0, 45.0], white), ([19.9, 60.0, 153.0, 45.0], white)];
        let figma = [([20.5, 9.0, 153.0, 45.0], white), ([20.5, 60.0, 153.0, 45.0], white)];

        // When both become blocks
        let (on_web, on_figma) = blocks(&web, &figma);

        // Then the near one starts on Figma's pixel and the far one a pixel before it
        let starts = |all: &[Block]| all.iter().map(|([x, ..], _)| *x).collect::<Vec<usize>>();
        assert_eq!((starts(&on_web), starts(&on_figma)), (vec![21, 20], vec![21, 21]));
    }
}
