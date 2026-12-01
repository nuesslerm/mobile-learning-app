local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local chat = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local first = tabs .. " " .. chat .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"
local second = tabs .. " " .. chat .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"

local function send(prompt, reply)
  local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(ready, {timeout = 30000})
  local bounds = device:get_element(ready).bounds
  local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = center})
  device:input_text(prompt)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = reply}, {timeout = 30000})
end

run_flow("Given a completed source reply, when forking from its assistant menu and sending, then the destination reads the attached transcript", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  device:tap_on({css = "button[aria-label='Create workspace']"})
  device:tap_on({css = "button[aria-label='Target branch']"})
  device:tap_on({css = "[role='option'][data-value='fixture-target']"})
  local create = {css = "[role='dialog'] button[aria-label='Create']"}
  device:tap_on(create)
  device:assert_visible({id = "composer-input"}, {timeout = 30000})
  device:assert_not_visible(create)
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  send("Populate older closed chat fixture.", "^Fixture warm-up complete[.]$")
  device:tap_on({css = "[aria-label='Show message actions']"})
  device:tap_on({text = "^Fork to new tab.*$"})
  device:assert_visible({css = second .. "[aria-selected='true']"})
  device:assert_visible({css = "[aria-label^='Remove Transcript of '][aria-label$='.md']"})
  device:assert_not_visible({text = "^Fixture warm-up complete[.]$"})
  send("Read attached transcript.", "^Fixture read the closed transcript[.]$")
  device:tap_on({css = first})
  device:assert_visible({css = first .. "[aria-selected='true']"})
  device:assert_visible({text = "^Fixture warm-up complete[.]$"})
  device:assert_not_visible({text = "^Fixture read the closed transcript[.]$"})
end)
