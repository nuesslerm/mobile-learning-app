local function tap_composer()
  local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(ready, {timeout = 30000})
  local bounds = device:get_element(ready).bounds
  local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = center})
end

device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
device:tap_on({text = "Home"})
device:tap_on({css = "button[aria-label='Create workspace']"})
device:tap_on({css = "button[aria-label='Target branch']"})
device:tap_on({css = "[role='option'][data-value='fixture-target']"})
device:tap_on({css = "[role='dialog'] button[aria-label='Create']"})
device:assert_visible({id = "composer-input"}, {timeout = 30000})
device:assert_not_visible({css = "[role='dialog'] button[aria-label='Create']"})
device:assert_not_visible({text = "^Waiting for workspace$"}, {timeout = 30000})
device:assert_not_visible({text = "Fixture stream: first segment."})
tap_composer()
device:input_text("Send the two synthetic stream segments.")
device:tap_on({id = "composer-send-button"})
device:assert_visible({text = "Fixture stream: first segment."}, {timeout = 30000})
device:assert_not_visible({text = "Fixture stream: second segment."})
device:assert_visible({text = "Fixture stream: second segment."}, {timeout = 30000})
device:assert_not_visible({text = "View logs"})
device:assert_not_visible({text = "Something failed while creating your workspace"})
dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-context-usage.lua")

local disconnected_issue_picker = dofile("clis/conductor-serve/tests/fixtures/conductor/disconnected-issue-picker.lua")
local draft = "Keep this fixture draft."
tap_composer()
device:input_text(draft)
disconnected_issue_picker(draft)
device:tap_on({text = "Home"})
local workspace = "a[data-testid='left-sidebar-workspace-item']"
if not device:get_element({css = workspace}) then
  device:tap_on({text = "conductor-fixture"})
end
device:tap_on({css = workspace})
device:assert_visible({id = "composer-input", text = draft})
