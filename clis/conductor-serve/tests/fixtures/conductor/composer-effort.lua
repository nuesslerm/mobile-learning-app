run_flow("Given an idle Codex composer, when changing effort, then the model label shows Medium", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:tap_on({point = "25%,94.3%"}, {label = "Open model menu"})
  device:assert_visible({text = "Add models"})
  device:assert_visible({text = "Fast"})
  device:tap_on({text = "Effort"})
  device:tap_on({text = "Medium"})
  local model = os.getenv("WF_CONDUCTOR_FIXTURE_CODEX_LABEL") or "GPT-5.6 Sol"
  device:assert_visible({text = model .. " Medium"})
  if device:get_element({text = "^Add models$"}) then
    device:press_key("Escape")
    device:assert_not_visible({text = "^Add models$"})
  end
end)
