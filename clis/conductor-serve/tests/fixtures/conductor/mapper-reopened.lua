device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
device:tap_on({text = "Home"})
local workspace = "a[data-testid='left-sidebar-workspace-item']"
if not device:get_element({css = workspace}) then
  device:tap_on({text = "conductor-fixture"})
end
device:tap_on({css = workspace})
device:assert_visible({text = "Send the two synthetic stream segments."}, {timeout = 30000})
device:assert_visible({text = "Fixture stream: first segment."}, {timeout = 30000})
device:assert_visible({text = "Fixture stream: second segment."}, {timeout = 30000})
device:assert_visible({id = "composer-input", text = "Keep this fixture draft."})
dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-context-usage.lua")
