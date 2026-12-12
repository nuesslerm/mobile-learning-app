dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local first = tabs .. " " .. group .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"
local second = tabs .. " " .. group .. " ~ " .. group .. " > button[role='tab']"
local third = tabs .. " " .. group .. " ~ " .. group .. " ~ " .. group .. " > button[role='tab']"
local check_usage = dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-claude-usage.lua")

local function select_sonnet()
  device:tap_on({text = "GPT-5[.]6 Sol.*"})
  device:assert_visible({text = "^Sonnet 4[.]6.*$"}, {timeout = 15000})
  device:tap_on({text = "^Sonnet 4[.]6.*$"})
  device:assert_not_visible({text = "^Add models$"})
  device:assert_visible({text = "^Sonnet 4[.]6.*$"})
end

local function send(prompt, reply)
  local composer = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(composer, {timeout = 30000})
  device:tap_on(composer)
  device:input_text(prompt)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = reply}, {timeout = 30000})
end

run_flow("Given an empty Codex tab, when selecting Sonnet, then its existing tab and empty draft are retained", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:tap_on({css = first})
  select_sonnet()
  device:assert_visible({css = first .. "[aria-selected='true']"})
  device:assert_not_visible({css = third})
  device:assert_visible({id = "composer-input"})
end)

run_flow("Given a populated Codex chat, when selecting and sending to Sonnet, then a separate tab shows Claude usage without quota data", function()
  device:tap_on({css = second})
  send("Send the two synthetic stream segments.", "^Fixture stream: second segment[.]$")
  select_sonnet()
  device:assert_visible({css = third .. "[aria-selected='true']"})
  device:assert_not_visible({text = "^Fixture stream: second segment[.]$"})
  device:assert_not_visible({css = "[aria-label^='Remove Transcript of ']"})
  send("Send to the selected Claude fixture.", "^Fixture reported Claude usage[.]$")
  check_usage()
  device:tap_on({css = second .. ":not(" .. third .. ")"})
  device:assert_visible({text = "^Send the two synthetic stream segments[.]$"})
  device:assert_visible({text = "^Fixture stream: second segment[.]$"})
  device:assert_not_visible({text = "^Fixture reported Claude usage[.]$"})
  device:tap_on({css = third})
  device:assert_visible({text = "^Fixture reported Claude usage[.]$"})
end)
