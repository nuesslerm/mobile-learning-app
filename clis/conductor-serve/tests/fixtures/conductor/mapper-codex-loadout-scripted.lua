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

if mode == "share" then
  run_flow("Given a Sol draft and two favorites, when sharing rejects one link and accepts the retry, then the draft remains", function()
    type_prompt("Keep this Sol draft.")
    device:tap_on(sol)
    device:tap_on({text = "^Add models$"})
    local share = {css = "button[title='Open a shareable page for your loadout']"}
    local opened = {css = "body[data-wf-loadout-opened='true']"}
    device:tap_on(share)
    device:assert_visible({text = "^Could not open your loadout[.] Try again[.]$"})
    device:assert_visible({css = "body[data-wf-loadout-opened='false']"})
    device:tap_on(share)
    device:assert_visible(opened)
    device:tap_on({css = "button", text = "^Back$"})
    device:assert_visible({id = "composer-input", text = "^Keep this Sol draft[.]$"})
    device:assert_visible(sol)
  end)
  return
end

if mode == "reorder" then
  run_flow("Given a Sol draft and two saved favorites, when Terra becomes default, then a new Terra chat sends and Sol retains its draft", function()
    device:assert_not_visible({text = "^Waiting for workspace$"}, {timeout = 30000})
    type_prompt("Keep this Sol draft.")
    device:tap_on(sol)
    device:tap_on({text = "^Add models$"})
    local sol_tile = "button[aria-label='Change agent (GPT-5.6 Sol)']"
    local terra_tile = "button[aria-label='Change agent (GPT-5.6 Terra)']"
    device:drag(center({css = terra_tile}), center({css = sol_tile}))
    device:extended_wait_until({condition = function()
      local badge = device:get_element({text = "^DEFAULT$"})
      local tile = device:get_element({css = terra_tile})
      return badge and tile and badge.bounds.left >= tile.bounds.left and badge.bounds.right <= tile.bounds.right
    end})
    device:tap_on({css = "button", text = "^Back$"})
    local draft = {id = "composer-input", text = "^Keep this Sol draft[.]$"}
    device:assert_visible(draft)
    device:assert_visible(sol)
    device:tap_on({css = "[role='tablist'] button[data-wf-chat-tap-ready]"})
    device:assert_not_visible(draft)
    device:assert_visible(terra)
    type_prompt("Use the reordered Terra default.")
    device:tap_on({id = "composer-send-button"})
    local reply = {text = "^Fixture used the Terra default[.]$"}
    device:assert_visible(reply, {timeout = 30000})
    local chat = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
    device:tap_on({css = "[role='tablist'] :nth-child(2 of " .. chat .. ") > button[role='tab']"})
    device:assert_visible(draft)
    device:assert_visible(sol)
    device:assert_not_visible(reply)
    device:tap_on({css = "[role='tablist'] :nth-child(3 of " .. chat .. ") > button[role='tab']"})
    device:assert_visible(reply)
  end)
  return
end

if mode == "replace-model" or mode == "replace-agent" or mode == "effort-fast" then
  local draft = {id = "composer-input", text = "^Keep this Sol draft[.]$"}
  local tile = {css = "button[aria-label='Change agent (GPT-5.6 Terra)']"}
  local add_models = {text = "^Add models$"}
  run_flow("Given a saved Terra favorite and a Sol draft, when editing the favorite, then the original draft and slot are retained", function()
    device:assert_not_visible({text = "^Waiting for workspace$"}, {timeout = 30000})
    type_prompt("Keep this Sol draft.")
    device:tap_on(sol)
    device:tap_on(add_models)
    device:tap_on(tile)
    if mode == "replace-model" then
      device:tap_on({text = "^Model$"})
      device:tap_on({css = "[role^='menuitem']", text = "^GPT-5[.]6 Luna$"})
    elseif mode == "replace-agent" then
      device:tap_on({text = "^Agent$"})
      device:tap_on({css = "[role^='menuitem']", text = "^Claude Code$"})
    else
      local effort = {text = "^Effort$"}
      device:tap_on({text = "^Fast$"})
      if not device:get_element(effort) then
        device:tap_on(tile)
      end
      device:tap_on(effort)
      device:tap_on({text = "^High$"})
    end
    device:tap_on({css = "button", text = "^Back$"})
    device:assert_visible(draft)
    device:tap_on(sol)
    if mode ~= "effort-fast" then
      device:assert_not_visible(terra)
    end
    if mode == "replace-agent" then
      device:assert_visible({text = "^Fable 5[.]2.*$"})
      device:press_key("Escape")
      device:assert_visible(draft)
      device:assert_visible(sol)
      return
    end
    local selected = mode == "replace-model" and {text = "^GPT-5[.]6 Luna.*$"} or terra
    device:tap_on(selected)
    device:assert_visible(selected)
    device:tap_on({id = "composer-send-button"})
    device:assert_visible({text = "^Fixture used the edited loadout[.]$"}, {timeout = 30000})
  end)
  return
end

if mode == "remove" then
  local default_delete = {css = "button[aria-label='Delete loadout 1']"}
  local secondary_delete = {css = "button[aria-label='Delete loadout 2']"}
  local draft = {id = "composer-input", text = "^Keep this Sol draft[.]$"}
  local add_models = {text = "^Add models$"}
  local back = {css = "button", text = "^Back$"}
  local source = {css = "button[aria-label='Add GPT-5.6 Terra to loadout'] svg"}
  local free_slot = {text = "^Drop model here$"}

  local function check_picker()
    device:assert_visible(draft)
    device:tap_on(sol)
    device:assert_not_visible(terra)
    device:assert_visible(add_models)
  end

  run_flow("Given a Sol draft and a secondary Terra favorite, when using Delete, then only Sol remains selectable", function()
    device:assert_not_visible({text = "^Waiting for workspace$"}, {timeout = 30000})
    type_prompt("Keep this Sol draft.")
    device:tap_on(sol)
    device:tap_on(terra)
    device:tap_on(terra)
    device:tap_on(sol)
    device:tap_on(sol)
    device:tap_on(add_models)
    device:assert_not_visible(default_delete)
    device:tap_on(secondary_delete)
    device:assert_visible(free_slot)
    device:tap_on(back)
    check_picker()
  end)

  run_flow("Given Terra has been added back, when dragging it out of the loadout, then Sol and its draft remain", function()
    device:tap_on(add_models)
    device:drag(center(source), center(free_slot))
    device:assert_visible(secondary_delete)
    local tile = {css = "button[aria-label='Change agent (GPT-5.6 Terra)']"}
    device:drag(center(tile), center({text = "^Claude Code$"}))
    device:assert_not_visible(secondary_delete)
    device:assert_not_visible(default_delete)
    device:tap_on(back)
    check_picker()
    device:press_key("Escape")
    device:assert_visible(draft)
    device:assert_visible(sol)
  end)
  return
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
