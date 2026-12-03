dofile("clis/conductor-serve/tests/fixtures/conductor/stream-history.lua")
device:assert_visible({text = "GPT-5.6 Sol Medium"})
device:assert_visible({id = "composer-input", text = "Keep this fixture draft."})
dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-context-usage.lua")
