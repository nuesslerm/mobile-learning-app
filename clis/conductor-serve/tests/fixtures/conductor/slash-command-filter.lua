run_flow("Given an empty composer, when typing /goal and removing its suffix, then the slash menu filters and expands", function()
  local composer = {id = "composer-input"}
  local goalHelp = {text = "Set the objective Codex should keep working toward"}
  local clearHelp = {text = "Close this tab and start a fresh chat"}
  device:tap_on(composer)
  device:input_text("/goal")
  device:assert_visible({id = composer.id, text = "^/goal$"})
  device:assert_visible(goalHelp)
  device:assert_not_visible(clearHelp)
  for _, prefix in ipairs({"/goa", "/go", "/g", "/"}) do
    device:press_key("Backspace")
    device:assert_visible({id = composer.id, text = "^" .. prefix .. "$"})
  end
  device:assert_visible(goalHelp)
  device:assert_visible(clearHelp)
  device:press_key("Backspace")
  device:assert_not_visible({id = composer.id, text = "^/$"})
  device:assert_not_visible(goalHelp)
end)
