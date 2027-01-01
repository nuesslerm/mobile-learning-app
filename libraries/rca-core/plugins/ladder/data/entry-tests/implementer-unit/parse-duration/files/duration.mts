// parseDuration('1h 30m') returns milliseconds.
// Units are d, h, m, s and ms. Parts stand in any order, with or without spaces between them, each unit at most once.
// A number may have a decimal part ('1.5h'). A number alone is milliseconds ('250' is 250).
// Anything else, the empty string too, throws a RangeError whose message contains the input.
export function parseDuration(text) {
  throw new Error('not written yet');
}
