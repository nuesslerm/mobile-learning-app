dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local voice = {css = "button[aria-label='Speech to text']"}
local stop = {css = "button[aria-label='Stop recording']"}
local composer = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
local draft = {css = composer.css, text = "^Keep this draft[.]$"}
local transcript = {css = composer.css, text = "^Fixture dictation[.]$"}
local function step(name)
  device:assert_visible({css = "body[data-wf-voice-step='" .. name .. "']"})
end

run_flow("Given a draft, when dictation is denied by the microphone callback and a second attempt is cancelled, then the draft survives both", function()
  device:assert_visible(voice)
  device:tap_on(composer)
  device:input_text("Keep this draft.")
  step("denied")
  device:assert_visible({text = "^Microphone access denied[.]$"})
  device:assert_visible(voice)
  device:assert_visible(draft)
  device:tap_on(voice)
  step("connecting")
  device:tap_on(stop)
  step("cancelled")
  device:assert_visible(voice)
  device:assert_visible(draft)
  device:assert_not_visible({text = ".*Ignored late text[.].*"})
end)

run_flow("Given an empty chat, when finishing dictation, then the draft sends only after Send", function()
  local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
  local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  device:tap_on({css = tabs .. " " .. group .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"})
  device:tap_on(voice)
  step("recording")
  device:tap_on(stop)
  step("finished")
  device:assert_visible(voice)
  device:assert_visible(transcript)
  device:assert_not_visible({text = "^Fixture received the dictated text[.]$"})
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture received the dictated text[.]$"}, {timeout = 30000})
end)
