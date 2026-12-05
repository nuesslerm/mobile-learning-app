dofile("clis/conductor-serve/tests/fixtures/conductor/stream-history.lua")
local model = os.getenv("WF_CONDUCTOR_FIXTURE_CODEX_LABEL") or "GPT-5.6 Sol"
device:assert_visible({text = model .. " Medium"})
device:assert_visible({id = "composer-input", text = "Keep this fixture draft."})
dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-context-usage.lua")
