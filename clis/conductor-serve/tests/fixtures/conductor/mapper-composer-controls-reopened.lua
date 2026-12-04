local draft = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")

run_flow("Given a saved multiline draft, when reopening after restart, then the original chat retains both lines", function()
  draft.open()
  draft.verify()
  device:assert_visible({text = "^GPT-5[.]6 Sol.*"})
end)
