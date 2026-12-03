run_flow("Given two completed task snapshots, when reopening after restart, then both original task cards remain expandable", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  local first = {css = "[data-wf-task-summary-ready]", text = "^1/2 completed$"}
  local final = {css = "[data-wf-task-summary-ready]", text = "^2/2 completed$"}
  device:assert_visible({text = "^Fixture stream: second segment[.]$"}, {timeout = 30000})
  if not device:get_element(first) then
    device:tap_on({text = "^2 tool calls, 1 message$"})
  end
  device:assert_visible(first)
  device:assert_visible(final)
  device:tap_on(final)
  device:assert_visible({text = "^Inspect fixture input$"})
  device:assert_visible({text = "^Verify fixture output$"})
  device:tap_on({css = "div[class~='group/collapsible']:has(.invisible) span", text = "^Task list$"})
  device:assert_visible(first)
  device:tap_on(first)
  device:assert_visible({text = "^1 pending, 1 completed$"})
end)
