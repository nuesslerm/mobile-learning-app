dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given two completed Codex turns, when sending fixture prompts, then both replies finish", function()
  local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  for index, prompt in ipairs({"Set state one.", "Set state two."}) do
    device:assert_visible(ready, {timeout = 30000})
    local bounds = device:get_element(ready).bounds
    local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
    device:tap_on({point = center})
    device:input_text(prompt)
    device:tap_on({id = "composer-send-button"})
    device:assert_visible({text = "^Fixture checkpoint state " .. index .. " recorded[.]$"}, {timeout = 20000})
    device:assert_visible({css = "[aria-label^='Send message']"})
  end
end)

run_flow("Given two completed Codex turns, when recalling prompts in the composer, then the original order and unsent draft are preserved", function()
  local editor = "[data-testid='composer-input'] [contenteditable='true']"
  local up, down = "Remote Dpad Up", "Remote Dpad Down"
  dofile("clis/conductor-serve/tests/fixtures/conductor/focus-composer.lua")
  local first = {css = editor, text = "^Set state one[.]$"}
  local second = {css = editor, text = "^Set state two[.]$"}
  device:press_key(up)
  device:assert_visible(second)
  device:press_key(up)
  device:assert_visible(first)
  device:press_key(down)
  device:assert_visible(second)
  device:press_key(down)
  device:assert_not_visible(first)
  device:assert_not_visible(second)

  local draft = {css = editor, text = "^Fixture draft stays unsent[.]$"}
  device:input_text("Fixture draft stays unsent.")
  device:assert_visible(draft)
  device:press_key(up)
  device:assert_visible(draft)
  device:press_key(down)
  device:assert_visible(draft)
  device:press_key("Select all")
  device:press_key("Backspace")
  device:assert_not_visible(draft)
end)

run_flow("Given two completed Codex turns, when inspecting both message menus, then each menu matches its place in the transcript", function()
  dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-message-menus.lua")()
end)
