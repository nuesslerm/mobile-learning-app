dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given a plan in another tab, when returning through Home and choosing Hand off, then a new draft receives the plan", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:tap_on({css = "button[aria-label='Add']"})
  device:tap_on({text = "Plan mode"})
  device:assert_not_visible({text = "Add attachment"})
  local editor = "[data-testid='composer-input'] [contenteditable='true']"
  device:tap_on({css = editor})
  device:input_text("Prepare a synthetic review plan.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Verify fixture plan$"}, {timeout = 30000})
  local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  local tablist = "[role='tablist'] "
  local later = tablist .. group .. " ~ " .. group .. " > button[role='tab']"
  local first = {css = tablist .. group .. " > button[role='tab']:not(" .. later .. ")"}
  local second = {css = later}
  local third = {css = tablist .. group .. " ~ " .. group .. " ~ " .. group .. " > button[role='tab'][aria-selected='true']"}
  device:tap_on(first)
  device:tap_on({text = "^Home$"})
  device:assert_visible({css = "[aria-label='Needs plan response; Unread']"})
  device:tap_on({text = "^(Synthetic review plan|.*/mapper stream fixture)$"})
  device:assert_visible({css = first.css .. "[aria-selected='true']"})
  device:tap_on(second)
  device:tap_on({text = "^Hand off$"})
  device:assert_visible(third)
  device:assert_visible({css = "[aria-label='Remove plan.md']"})
  device:assert_not_visible({text = "^Executed fixture plan[.]$"})
  if os.getenv("WF_CONDUCTOR_FIXTURE_PLAN_HANDOFF_SEND") == "1" then
    device:tap_on({css = editor})
    device:input_text("Read the handed-off plan.")
    device:tap_on({id = "composer-send-button"})
    device:assert_visible({text = "^Fixture read the handed-off plan[.]$"}, {timeout = 30000})
  end
end)
