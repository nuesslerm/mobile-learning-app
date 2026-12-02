dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given an RCA Codex chat in Plan mode, when approving a returned plan, then the scripted implementation appears", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:tap_on({css = "button[aria-label='Add']"})
  device:tap_on({text = "Plan mode"})
  local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(ready, {timeout = 30000})
  local bounds = device:get_element(ready).bounds
  local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = center})
  device:input_text("Prepare a synthetic review plan.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Verify fixture plan$"}, {timeout = 30000})
  local approve = {text = "^Approve.*$"}
  device:assert_visible({text = "^Hand off$"})
  device:assert_visible(approve)
  device:tap_on(approve)
  device:assert_visible({text = "^Executed fixture plan[.]$"}, {timeout = 30000})
end)
