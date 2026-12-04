dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given checked and pending tasks in the checkout, when sending the Todos mention, then the provider reads that file", function()
  local composer = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(composer)
  local bounds = device:get_element(composer).bounds
  device:tap_on({point = string.format("%d,%d", math.floor(bounds.right - 12), math.floor((bounds.top + bounds.bottom) / 2))})
  device:input_text("@todos")
  device:tap_on({text = "^Todos$"})
  device:assert_visible({text = "^Remove todos[.]md$"})
  device:input_text(" Read the fixture todos.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture read one checked and one pending todo[.]$"}, {timeout = 30000})
end)
