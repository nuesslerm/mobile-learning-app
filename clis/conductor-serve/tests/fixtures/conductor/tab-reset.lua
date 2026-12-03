local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local composer = {id = "composer-input"}

run_flow("Given an idle chat, when submitting /clear, then a fresh composer replaces it", function()
  local reset = {text = "Close this tab and start a fresh chat"}
  local active = {css = tabs .. " button[role='tab'][aria-selected='true']"}
  device:assert_visible(active)
  device:tap_on(composer)
  device:input_text("/clear")
  device:assert_visible(reset)
  device:tap_on(reset)
  device:assert_visible({id = composer.id, text = "/clear"})
  device:tap_on({id = "composer-send-button"})
  device:assert_visible(composer)
  device:assert_not_visible({id = composer.id, text = "/clear"})
  device:assert_visible(active)
end)
