use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Desktop {
    pub sequence: u64,
    pub requested: Input,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ax: Option<Document>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Input {
    Ax,
    Screenshot,
    Hybrid,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    scope: Scope,
    blocks: Vec<Block>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Document,
    Visible,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Block {
    role: String,
    text: String,
}

impl Desktop {
    pub fn valid(&self, image: bool) -> bool {
        if self.sequence == 0 || self.sequence > 9_007_199_254_740_991 {
            return false;
        }
        let ax = self.ax.is_some();
        let delivered = match self.requested {
            Input::Ax => ax && !image,
            Input::Screenshot => !ax && image,
            Input::Hybrid => ax || image,
        };
        delivered && self.ax.as_ref().is_none_or(Document::valid)
    }
}

impl Document {
    fn valid(&self) -> bool {
        self.blocks.len() <= 2048
            && self.blocks.iter().any(|b| !b.text.trim().is_empty())
            && self.blocks.iter().all(|b| {
                !b.role.is_empty()
                    && b.role.len() <= 64
                    && b.role
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            })
            && self
                .blocks
                .iter()
                .map(|b| b.text.len() + b.role.len())
                .sum::<usize>()
                <= 128 * 1024
    }

    pub fn same_proposal(&self, other: &Self) -> bool {
        let title = |doc: &Self| doc.blocks.iter().position(|b| !b.text.trim().is_empty());
        self.design_title() && title(self).zip(title(other)).is_some_and(|(a, b)| {
            self.blocks[a].text.trim() == other.blocks[b].text.trim()
        })
    }

    pub fn design_title(&self) -> bool {
        self.blocks
            .iter()
            .find(|block| !block.text.trim().is_empty())
            .is_some_and(|block| {
                let title = block.text.trim().to_ascii_lowercase();
                [
                    "design doc",
                    "design document",
                    "design proposal",
                    "design notes",
                ]
                .iter()
                .any(|prefix| {
                    title.strip_prefix(prefix).is_some_and(|rest| {
                        rest.is_empty() || rest.starts_with([' ', ':', '–', '—', '-'])
                    })
                })
            })
    }

    pub fn single_edit(&self, next: &Self) -> bool {
        if self.scope != next.scope || self.blocks.len() != next.blocks.len() {
            return false;
        }
        let mut changes = self.blocks.iter().zip(&next.blocks).filter(|(a, b)| a != b);
        let Some((before, after)) = changes.next() else {
            return false;
        };
        if changes.next().is_some() || before.role != after.role {
            return false;
        }
        let mut a = before.text.chars();
        let mut b = after.text.chars();
        loop {
            let (left, right) = (a.next(), b.next());
            if left != right {
                return a.as_str() == b.as_str()
                    || right.is_some_and(|c| a.as_str().strip_prefix(c) == Some(b.as_str()))
                    || left.is_some_and(|c| b.as_str().strip_prefix(c) == Some(a.as_str()));
            }
            if left.is_none() {
                return false;
            }
        }
    }

    pub fn append_to(&self, prompt: &mut String) {
        self.append_after(None, prompt);
    }

    pub fn append_after(&self, previous: Option<&Self>, prompt: &mut String) {
        let scope = match self.scope {
            Scope::Visible => "visible content only",
            Scope::Document => "document including offscreen content",
        };
        // Preserve edits and ordering. Only elide an exact, complete preceding observation.
        let blocks = match previous
            .filter(|doc| doc.scope == self.scope)
            .and_then(|doc| self.blocks.strip_prefix(doc.blocks.as_slice()))
        {
            Some(extra) => {
                let _ = write!(prompt, "\nAccessibility text ({scope}) repeats the previous capture in full.");
                if !extra.is_empty() {
                    prompt.push_str(" Additional blocks:");
                }
                extra
            }
            None => {
                let _ = write!(prompt, "\nAccessibility text ({scope}):");
                self.blocks.as_slice()
            }
        };
        for block in blocks {
            let _ = write!(prompt, "\n[{}] {}", block.role, block.text);
        }
    }
}

const PREFIX: &str = "data:image/png;base64,";

fn window(url: &str, min_edge: u32) -> Option<(image::DynamicImage, usize)> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use image::{ImageFormat, ImageReader, Limits};
    use std::io::Cursor;
    let bytes = STANDARD.decode(url.strip_prefix(PREFIX)?).ok()?;
    let reader = || ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Png);
    let (width, height) = reader().into_dimensions().ok()?;
    if width.min(height) < min_edge || width.checked_mul(height)? > 16_000_000 {
        return None;
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(96 * 1024 * 1024);
    let mut input = reader();
    input.limits(limits);
    Some((input.decode().ok()?, bytes.len()))
}

// Canvas editors can expose an unchanged outline on every page. Ignore the toolbar,
// side panels and isolated changes such as a cursor or selection.
pub(crate) fn page_changed(previous: &str, current: &str) -> bool {
    use image::{GenericImageView, Pixel};
    let (Some((a, _)), Some((b, _))) = (window(previous, 240), window(current, 240)) else {
        return false;
    };
    if a.dimensions() != b.dimensions() {
        return false;
    }
    let (w, h) = a.dimensions();
    let mut changed_bands = 0;
    for band in 0..5 {
        let mut changed = 0;
        for row in 0..18 {
            for col in 50..150 {
                let y = (24 + band * 18 + row) * h / 120 + col % 5;
                let x = col * w / 200;
                let sample = |img: &image::DynamicImage| img.get_pixel(x, y).to_luma()[0];
                if sample(&a).abs_diff(sample(&b)) > 64 {
                    changed += 1;
                }
            }
        }
        if changed >= 36 {
            changed_bands += 1;
        }
    }
    changed_bands >= 3
}

pub(crate) fn preview(url: &str) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use image::{GenericImageView, ImageFormat};
    use std::io::Cursor;
    // Only halve high-resolution windows. Keep at least 900 pixels on the shorter edge.
    let (original, size) = window(url, 1800)?;
    let (width, height) = original.dimensions();
    let image = original.thumbnail_exact(width / 2, height / 2);
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png).ok()?;
    let png = data.into_inner();
    (png.len() < size).then(|| format!("{PREFIX}{}", STANDARD.encode(png)))
}
