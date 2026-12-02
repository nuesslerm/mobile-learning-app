dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local chat = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local second = {css = tabs .. " " .. chat .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
local active = {css = tabs .. " button[role='tab'][aria-selected='true']"}

local function focus_composer()
  local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(ready, {timeout = 30000})
  local bounds = device:get_element(ready).bounds
  local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = center})
end

local function close_active_chat()
  device:assert_visible({css = active.css .. ":has(span[title]:first-child, svg.text-unread[class~='size-2'])"}, {timeout = 30000})
  local bounds = device:get_element(active).bounds
  local close = string.format("%d,%d", math.floor(bounds.right - 10), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = close})
  device:assert_not_visible(second)
end

run_flow("Given a populated closed chat, when adding its suggested transcript, then the current draft gets a removable attachment", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  focus_composer()
  device:input_text("Populate older closed chat fixture.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture warm-up complete[.]$"}, {timeout = 20000})
  device:assert_visible({id = "composer-send-button"})
  close_active_chat()
  device:tap_on({css = tabs .. " button[data-wf-chat-tap-ready]"})
  device:assert_visible(second)
  close_active_chat()
  device:assert_not_visible({text = "^Fixture warm-up complete[.]$"})
  device:assert_visible({text = "^Add chat transcripts:$"})
  device:assert_visible({css = "[data-wf-transcript-suggestion]"})
  device:tap_on({css = "[data-wf-transcript-suggestion]"})
  device:assert_visible({text = "^Transcript of .+[.]md$"})
  device:assert_not_visible({text = "^Fixture warm-up complete[.]$"})
  if os.getenv("WF_CONDUCTOR_FIXTURE_TRANSCRIPT") == "remove" then
    device:tap_on({css = "[aria-label^='Remove Transcript of '][aria-label$='.md']"})
    device:assert_not_visible({text = "^Transcript of .+[.]md$"})
  else
    focus_composer()
    device:input_text("Read attached transcript.")
    device:tap_on({id = "composer-send-button"})
    device:assert_visible({text = "^Fixture read the closed transcript[.]$"}, {timeout = 20000})
    device:assert_visible({id = "composer-send-button"})
    device:assert_not_visible({text = "^Fixture warm-up complete[.]$"})
  end
end)
