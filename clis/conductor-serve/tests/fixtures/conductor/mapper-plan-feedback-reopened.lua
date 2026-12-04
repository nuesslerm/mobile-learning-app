run_flow("Given an Codex plan feedback, when reopening after restart, then its original chat keeps the proposal and the feedback response", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  device:assert_visible({text = "^Fixture received the plan feedback[.]$"}, {timeout = 30000})
  device:assert_visible({text = "^Verify fixture plan$"})
  device:assert_visible({text = "^Approve.*$"})
end)
