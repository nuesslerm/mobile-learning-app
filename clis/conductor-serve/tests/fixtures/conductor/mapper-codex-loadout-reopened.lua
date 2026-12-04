dofile("clis/conductor-serve/tests/fixtures/conductor/stream-history.lua")
device:assert_visible({text = "^GPT-5[.]6 Terra.*$"})
