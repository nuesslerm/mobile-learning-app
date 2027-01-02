//! The desktop captures of a problem in the order of their presses, whatever order they arrive in.
use crate::domain::problem::Source;

/// Whether a press shows what the one before it did.
pub fn same_view(previous: &Source, current: &Source) -> bool {
    previous.kind == current.kind
        && previous.ax() == current.ax()
        && previous.image == current.image
}

/// Whether a press is a one-character edit of the press before or after it.
pub fn correction(sources: &[Source], source: &Source) -> bool {
    let Some(press) = &source.desktop else {
        return false;
    };
    let Some(document) = source.ax() else {
        return false;
    };
    let index = insertion_point(sources, press.sequence);
    let adjacent = [
        sources[..index].iter().rev().find(|s| s.desktop.is_some()),
        sources.get(index),
    ];
    adjacent
        .into_iter()
        .flatten()
        .filter_map(Source::ax)
        .any(|ax| ax.single_edit(document))
}

fn insertion_point(sources: &[Source], sequence: u64) -> usize {
    sources
        .iter()
        .position(|s| s.desktop.as_ref().is_some_and(|p| p.sequence > sequence))
        .unwrap_or(sources.len())
}

/// Puts a press where its order says, and anything else last.
pub fn insert(sources: &mut Vec<Source>, source: Source) {
    let index = source.desktop.as_ref().map_or(sources.len(), |press| {
        insertion_point(sources, press.sequence)
    });
    sources.insert(index, source);
}
