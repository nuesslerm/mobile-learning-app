# Logging: shared redaction

One behaviour, two implementations: `libraries/logging/rust/src/infrastructure/redact.rs` (Rust) and
`frontend/libraries/logging/src/core/primitives/secretRedaction.ts` (TypeScript). `cases.json` is the contract; both
run it (`libraries/logging/rust/tests/redaction.rs`, `frontend/libraries/logging/src/core/__tests__/redactionCases.test.ts`).

- **Placeholder:** `[REDACTED]`.
- **Sensitive name:** a field name that, lower-cased, contains `token`, `secret`, `password`, `passwd`, `cookie`,
  `authorization`, `apikey`, `api_key`, `privatekey`, `private_key` or `credential`. Its value is replaced whole.
- **Known secrets:** a value of at least 8 characters is replaced wherever it stands in text, longest first. Shorter
  values are ignored.
- **Text patterns:** an email, a JWT (`eyJ` + three dotted segments of 5+ characters) and a 13 to 19 digit run (spaces
  or dashes between digits) are replaced in any text.
- **Other values:** scrubbed like text.

`cases.json` keys: `keys` (`name`, `sensitive`), `scrub` (`secrets`, `input`, `output`), `fields` (`key`, `value`, `output`).
