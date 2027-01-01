# import.mts

Reads a CSV file and writes it as a JSON array of objects, one per record, with the names of the first line as keys. Every value is a string.

- Fields are separated by commas; lines end with LF or CRLF; the last line may have no line end. Empty lines are skipped.
- A field in double quotes may hold commas, line breaks and `""`, which stands for one double quote.
- The JSON is indented by 2 spaces and ends with a line break. On success the program prints `<n> records` and exits 0.
- A record with more or fewer fields than the first line: print `record <n>: <found> fields, not <wanted>` on stderr (records count from 1, the first line is not one), exit 1, and leave the output file as it was.
- A missing input file, or a wrong number of arguments: a message on stderr, exit 2.
