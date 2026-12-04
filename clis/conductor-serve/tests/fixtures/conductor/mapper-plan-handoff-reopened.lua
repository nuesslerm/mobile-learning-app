local sent = os.getenv("WF_CONDUCTOR_FIXTURE_PLAN_HANDOFF_SEND") == "1"
local destination = sent and {text = "^Fixture read the handed-off plan[.]$"} or {css = "[aria-label='Remove plan.md']"}

run_flow("Given a plan handed off to a destination chat, when restarting, then the destination and original proposal reopen", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "^Home$"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  local tablist = "[role='tablist'] "
  local later = tablist .. group .. " ~ " .. group
  local third = later .. " ~ " .. group .. " > button[role='tab']"
  local second = later .. " > button[role='tab']:not(" .. third .. ")"
  device:assert_visible({css = third .. "[aria-selected='true']"})
  device:assert_visible(destination)
  device:tap_on({css = second})
  device:assert_visible({text = "^Verify fixture plan$"})
  device:assert_not_visible({text = "^Approve.*$"})
  device:assert_not_visible({text = "^Executed fixture plan[.]$"})
  if sent then device:assert_not_visible(destination) end
  device:tap_on({css = third})
  device:assert_visible(destination)
end)
