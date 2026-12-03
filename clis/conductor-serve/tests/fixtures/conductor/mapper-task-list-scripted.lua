dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given a Codex turn with two plan updates, when opening both cards, then each displays its own ordered tasks", function()
  device:assert_not_visible({text = "^Waiting for workspace$"}, {timeout = 30000})
  local composer = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(composer, {timeout = 30000})
  local bounds = device:get_element(composer).bounds
  local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = center})
  device:input_text("Show the fixture tasks.")
  device:tap_on({id = "composer-send-button"})
  local first = {css = "[data-wf-task-summary-ready]", text = "^1/2 completed$"}
  local final = {css = "[data-wf-task-summary-ready]", text = "^2/2 completed$"}
  device:assert_visible({text = "^Fixture stream: second segment[.]$"}, {timeout = 30000})
  device:assert_visible({css = "button[aria-label='Show message actions']"}, {timeout = 30000})
  local summary = {text = "^2 tool calls, 1 message$"}
  device:assert_visible(summary, {timeout = 15000})
  if not device:get_element({text = "^1/2 completed$"}) then
    device:tap_on(summary)
  end
  device:assert_visible(first)
  device:assert_visible(final)
  device:tap_on(final)
  device:assert_visible({text = "^Inspect fixture input$"})
  device:assert_visible({text = "^Verify fixture output$"})
  device:tap_on({css = "div[class~='group/collapsible']:has(.invisible) span", text = "^Task list$"})
  device:assert_not_visible({text = "^Verify fixture output$"})
  device:assert_visible(first)
  device:tap_on(first)
  device:assert_visible({text = "^1 pending, 1 completed$"})
end)
