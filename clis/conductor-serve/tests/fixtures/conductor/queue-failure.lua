local home = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")
local editor = {css = "[data-testid='composer-input'] [contenteditable='true']"}
local rows = "[aria-label='Queued messages'] [role='option']"
local first = rows .. ":nth-of-type(1)"
local second = rows .. ":nth-of-type(2)"
local tabs = "[role='tablist'] div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local sibling = {css = tabs .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"}
local original = {css = tabs .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
local paused = {text = "^Queue paused$"}
local reply = {text = "^Fixture recovered after interruption[.]$"}

local function send(text)
  device:tap_on(editor)
  device:input_text(text)
  device:tap_on({id = "composer-send-button"})
end

local function verify()
  device:assert_visible(reply, {timeout = 20000})
  device:assert_visible({text = "^Resume this queued message[.]$"})
  device:assert_not_visible({css = rows})
  device:assert_not_visible({text = "^Discard this failed message[.]$"})
end

if os.getenv("WF_CONDUCTOR_FIXTURE_QUEUE_FAILURE_REOPEN") == "1" then
  home.open()
  run_flow("Given the queue recovered, when reopening after restart, then only the retried reply remains", verify)
  return
end

if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then home.open()
else dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua") end

run_flow("Given two failed follow-ups, when copying and discarding one and retrying the other, then Resume sends only the retried prompt", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  send("Start held turn.")
  device:assert_visible({text = "^Fixture partial response[.]$"}, {timeout = 20000})
  send("Resume this queued message.")
  device:assert_visible({css = first, text = ".*Resume this queued message[.].*"})
  send("Discard this failed message.")
  device:assert_visible({css = second, text = ".*Discard this failed message[.].*"})
  device:tap_on({css = "button:has(svg[class~='size-2.5'][class~='fill-current'])"})
  device:assert_visible(paused)
  device:assert_visible({css = "body[data-wf-queue-failure='seeded']"})
  device:tap_on(sibling)
  device:assert_not_visible({css = rows})
  device:tap_on(original)
  device:assert_visible(paused)
  device:tap_on({css = second .. " button", text = "^Copy$"})
  device:assert_visible({css = second .. " button", text = "^Copied$"})
  device:assert_visible({css = "body[data-wf-queue-clipboard='Discard this failed message.']"})
  device:tap_on({css = second .. " button", text = "^Discard$"})
  device:assert_not_visible({css = second})
  device:tap_on({css = first .. " button", text = "^Retry$"})
  device:assert_not_visible({css = first .. " button", text = "^Retry$"})
  device:assert_visible({css = first, text = ".*Resume this queued message[.].*"})
  device:assert_visible(paused)
  device:assert_not_visible(reply)
  device:tap_on({css = "button", text = "^Resume$"})
  verify()
end)
