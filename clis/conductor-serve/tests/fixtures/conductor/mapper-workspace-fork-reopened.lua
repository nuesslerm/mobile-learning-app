device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
device:tap_on({text = "Home"})
local workspace = "a[data-testid='left-sidebar-workspace-item']"
if not device:get_element({css = workspace}) then
  device:tap_on({text = "conductor-fixture"})
end
run_flow("Given a completed workspace fork, when restarting the gateway and renderer, then the destination keeps its own transcript", function()
  device:tap_on({css = workspace, text = "^Fork of .+"})
  device:assert_visible({text = "^Fixture read the closed transcript[.]$"}, {timeout = 30000})
  device:assert_not_visible({text = "^Fixture warm-up complete[.]$"})
end)
