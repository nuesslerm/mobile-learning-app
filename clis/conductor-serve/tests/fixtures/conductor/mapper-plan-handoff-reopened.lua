run_flow("Given a plan handed off to an unsent draft, when restarting, then the destination keeps its plan and the source keeps its proposal", function()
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
  device:assert_visible({css = "[aria-label='Remove plan.md']"})
  device:tap_on({css = second})
  device:assert_visible({text = "^Verify fixture plan$"})
  device:assert_not_visible({text = "^Approve.*$"})
  device:assert_not_visible({text = "^Executed fixture plan[.]$"})
  device:tap_on({css = third})
  device:assert_visible({css = "[aria-label='Remove plan.md']"})
end)
