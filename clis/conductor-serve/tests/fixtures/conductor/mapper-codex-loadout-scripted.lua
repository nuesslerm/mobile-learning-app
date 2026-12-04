dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local function center(sel)
  device:assert_visible(sel)
  local bounds = device:get_element(sel).bounds
  return string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
end

local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
local mode = os.getenv("WF_CONDUCTOR_FIXTURE_CODEX_LOADOUT")
local sol = {text = "^GPT-5[.]6 Sol.*$"}
local terra = {text = "^GPT-5[.]6 Terra.*$"}

local function type_prompt(prompt)
  device:assert_visible(ready, {timeout = 30000})
  device:tap_on(ready)
  device:input_text(prompt)
end

if mode == "shortcut" then
  run_flow("Given a populated Sol chat, when pressing Control-Command-2, then the original chat sends the next turn as Terra", function()
    device:assert_not_visible({text = "^Waiting for workspace$"}, {timeout = 30000})
    device:assert_visible(sol)
    type_prompt("Use the first loadout.")
    device:tap_on({id = "composer-send-button"})
    device:assert_visible({text = "^Fixture used Sol[.]$"}, {timeout = 30000})
    device:press_key("Ctrl+Meta+2")
    device:assert_visible(terra)
    device:assert_visible({text = "^Use the first loadout[.]$"})
    type_prompt("Use the second loadout.")
    device:tap_on({id = "composer-send-button"})
    device:assert_visible({text = "^Fixture used Terra[.]$"}, {timeout = 30000})
    device:assert_visible({text = "^Fixture used Sol[.]$"})
  end)
  return
end

run_flow("Given a Sol chat, when selecting the saved Terra loadout, then the original chat sends the fixture prompt as Terra", function()
  device:assert_not_visible({text = "^Waiting for workspace$"}, {timeout = 30000})
  local prompt = "Send the two synthetic stream segments."
  local drag_add = mode == "drag-add"
  if drag_add then
    type_prompt(prompt)
    device:tap_on(sol)
    device:tap_on({text = "^Add models$"})
    device:assert_visible({text = "^Default models$"})
    local handle = {css = "button[aria-label='Add GPT-5.6 Terra to loadout'] svg"}
    local slot = {text = "^Drop model here$"}
    device:drag(center(handle), center(slot))
    device:tap_on({css = "button", text = "^Back$"})
    device:assert_visible({id = "composer-input", text = "^Send the two synthetic stream segments[.]$"})
  end
  device:tap_on(sol)
  device:tap_on(terra)
  device:assert_visible(terra)
  if not drag_add then
    type_prompt(prompt)
  end
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture stream: second segment[.]$"}, {timeout = 30000})
end)
