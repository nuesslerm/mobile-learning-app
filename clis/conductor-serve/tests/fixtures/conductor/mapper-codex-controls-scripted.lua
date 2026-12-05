local home = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")
if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then home.open()
else dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua") end

local model = {text = "^GPT-5[.]6 Sol.*"}
local add = {css = "button[aria-label='Add']"}

local function send(prompt, state, menu, reply)
  device:tap_on({css = "[data-testid='composer-input'][data-wf-composer-ready]"})
  device:input_text(prompt)
  device:assert_visible({css = "body[data-wf-codex-controls='" .. state .. "']"})
  device:assert_visible({text = "^GPT-5[.]6 Sol\\s+Extra high.*"})
  device:tap_on(add)
  device:assert_visible({text = menu})
  device:press_key("Escape")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = reply}, {timeout = 30000})
end

run_flow("Given a Codex draft, when changing effort, speed and Plan with shortcuts, then both sends use the selected settings", function()
  device:tap_on(model)
  device:tap_on({text = "^Effort.*"})
  device:tap_on({text = "^High$"})
  device:assert_visible({text = "^GPT-5[.]6 Sol High.*"})
  if device:get_element({text = "^Add models$"}) then device:press_key("Escape") end
  send("Plan hotkeys.", "plan", "^Exit plan mode(\\s.*)?$", "^Fixture used Plan shortcuts[.]$")
  send("Normal hotkeys.", "default", "^Plan mode(\\s.*)?$", "^Fixture cleared Plan and Fast[.]$")
  device:assert_visible({text = "^Fixture used Plan shortcuts[.]$"})
end)
