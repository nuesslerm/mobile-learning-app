# GET /orders/:id

A JSON object with exactly these fields; a field that is not listed is an error:

| field | type | rule |
|---|---|---|
| `id` | string | `ord_` and then 8 lowercase letters or digits |
| `status` | string | `open`, `paid` or `cancelled` |
| `lines` | array | at least one line |
| `totalCents` | integer | the sum of `quantity * unitCents` of all lines |
| `paidAt` | string | ISO 8601 in UTC, as `2026-12-31T23:59:00Z`; there when `status` is `paid`, absent otherwise |

A line is an object with exactly `sku` (string, not empty), `quantity` (integer, 1 or more) and `unitCents` (integer, 0 or more).
