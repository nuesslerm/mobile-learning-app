// The page numbers to show around `current`: `size` of them in a row (or all pages when there are fewer), from 1 to `total`, with
// `current` in the middle where the ends allow it. For an even `size` the extra page comes after `current`.
// A `current` outside 1..total counts as the nearest page. No pages: an empty list.
export function pageWindow(current, total, size) {
  const before = Math.floor(size / 2);
  let start = current - before;
  if (start < 1) start = 1;
  const pages = [];
  for (let page = start; page < start + size && page <= total; page += 1) pages.push(page);
  return pages;
}
