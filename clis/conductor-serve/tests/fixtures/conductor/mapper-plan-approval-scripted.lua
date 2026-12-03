dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given an RCA Codex chat in Plan mode, when approving a returned plan, then the scripted implementation appears", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:tap_on({css = "button[aria-label='Add']"})
  device:tap_on({text = "Plan mode"})
  device:assert_not_visible({text = "Add attachment"})
  local editor = "[data-testid='composer-input'] [contenteditable='true']"
  device:tap_on({css = editor})
  device:assert_visible({css = editor .. ":focus"})
  device:input_text("Prepare a synthetic review plan.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Verify fixture plan$"}, {timeout = 30000})
  local approve = {text = "^Approve.*$"}
  device:assert_visible({text = "^Hand off$"})
  device:assert_visible(approve)
  device:tap_on(approve)
  device:assert_visible({text = "^Executed fixture plan[.]$"}, {timeout = 30000})
end)
