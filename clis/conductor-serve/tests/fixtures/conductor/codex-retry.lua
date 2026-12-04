local home = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")
local mode = assert(os.getenv("WF_CONDUCTOR_FIXTURE_AGENT_RETRY"))
local editor = {css = "[data-testid='composer-input'] [contenteditable='true']"}
local reply = {text = "^Fixture Codex recovered[.]$"}
local error_message = {text = ".*Fixture Codex turn failed[.].*"}
local warmup = {text = "^Fixture Codex warm-up[.]$"}
local attach = {css = "[aria-label^='Remove Transcript of ']"}
local tabs = "[role='tablist'] "
local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local source = {css = tabs .. group .. " ~ " .. group .. " > button[role='tab']"}
local destination = {css = tabs .. group .. " ~ " .. group .. " ~ " .. group .. " > button[role='tab']"}
source.css = source.css .. ":not(" .. destination.css .. ")"

local function send(text)
  device:tap_on(editor)
  device:input_text(text)
  device:tap_on({id = "composer-send-button"})
end

local function verify_handoff()
  device:tap_on(destination)
  device:assert_visible(attach)
  device:assert_not_visible(error_message)
  device:tap_on(source)
  device:assert_visible(warmup)
  device:assert_visible(error_message)
end

if os.getenv("WF_CONDUCTOR_FIXTURE_RETRY_REOPEN") == "1" then
  home.open()
  run_flow("Given the source chat reopens, then the original retry outcome remains", function()
    if mode == "new-chat" then verify_handoff() else device:assert_visible(reply) end
  end)
  return
end

if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then home.open()
else dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua") end

run_flow("Given a failed Codex turn, when using Retry, then the expected recovery stays with its chat", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  if mode == "new-chat" then
    send("Warm up this Codex chat.")
    device:assert_visible(warmup, {timeout = 20000})
  end
  send("Retry this synthetic Codex turn.")
  device:assert_visible(error_message, {timeout = 20000})
  if mode == "new-chat" then
    device:tap_on({text = "^Retry in new chat$"})
    device:assert_visible(destination)
    verify_handoff()
  else
    device:tap_on({text = "^Retry$"})
    device:assert_visible(reply, {timeout = 20000})
  end
end)
