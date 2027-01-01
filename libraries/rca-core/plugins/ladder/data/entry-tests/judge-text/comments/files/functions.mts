// The last `count` items of the list, in order; all of them when there are fewer. `count` is 0 or more.
const lastItems = (list, count) => list.slice(-count);

// Whether the year is a leap year of the Gregorian calendar.
const isLeap = (year) => year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);

// The numbers sorted from small to large; the list that was passed in stays as it is.
const sorted = (numbers) => [...numbers].sort();

// The text without spaces at its start and end, and with every run of spaces inside it made one space.
const tidy = (text) => text.split(' ').filter((word) => word !== '').join(' ');

// The average of the numbers, or null for an empty list.
const average = (numbers) => numbers.reduce((sum, n) => sum + n, 0) / numbers.length || null;

// Calls `task` up to three times until it does not throw, and returns its result; throws the last error when all three fail.
async function threeTries(task) {
  for (let attempt = 1; ; attempt += 1) {
    try {
      return task();
    } catch (error) {
      if (attempt === 3) throw error;
    }
  }
}

// How many whole days lie between two dates given as milliseconds since 1970, whichever comes first.
const daysBetween = (a, b) => Math.floor(Math.abs(a - b) / 86_400_000);

// The value of `key` in the query string, decoded; undefined when it is not there.
const queryValue = (query, key) => new URLSearchParams(query).get(key) ?? undefined;
