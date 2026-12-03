device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
device:tap_on({text = "Home"})
local workspace = "a[data-testid='left-sidebar-workspace-item']"
if not device:get_element({css = workspace}) then
  device:tap_on({text = "conductor-fixture"})
end
device:tap_on({css = workspace})
run_flow("Given a sent terminal mention, when reopening, then the prompt and reply remain", function()
  device:assert_visible({text = "^Fixture read the terminal snapshot[.]$"}, {timeout = 30000})
  device:assert_visible({text = ".*Inspect this fixture terminal snapshot[.].*"})
end)
