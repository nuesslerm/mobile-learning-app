local mode = assert(os.getenv("WF_CONDUCTOR_FIXTURE_STEERING"))
local home = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")
local editor = {css = "[data-testid='composer-input'] [contenteditable='true']"}
local send = {id = "composer-send-button"}
local rows = "[aria-label='Queued messages'] [role='option']"
local reply = {text = "^Fixture acknowledged steering[.]$"}
local followup = {text = ({edit = "^Steer this fixture[.] Revised[.]$",
                          ["keyboard-edit"] = "^Steer this fixture[.] Revised[.] Again[.]$"})[mode] or "^Steer this fixture[.]$"}

local function enter(text)
  device:tap_on(editor)
  device:input_text(text)
end

local function revise(original, expected, suffix)
  device:assert_visible({css = editor.css, text = original})
  device:tap_on(editor)
  device:press_key("Ctrl+End")
  device:input_text(suffix or " Revised.")
  if expected then device:assert_visible({css = editor.css, text = expected}) end
end

local function verify()
  device:assert_visible(reply, {timeout = 20000})
  device:assert_visible(followup)
  device:assert_not_visible({css = rows})
  if mode == "keyboard" then
    device:assert_visible({css = editor.css, text = "^This draft stays unsent[.]$"})
  end
end

if os.getenv("WF_CONDUCTOR_FIXTURE_STEERING_REOPEN") == "1" then
  home.open()
  run_flow("Given the original chat has reopened, then its steered reply is visible and the queue is empty", verify)
  return
end
if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then home.open()
else dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua") end

run_flow("Given a held Codex turn, when steering with a follow-up, then that turn receives exactly one steer", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  enter("Start held turn.")
  device:tap_on(send)
  device:assert_visible({text = "^Fixture partial response[.]$"}, {timeout = 20000})
  enter("Steer this fixture.")
  device:tap_on(send)
  if mode ~= "direct" then
    device:assert_visible({css = rows, text = ".*Steer this fixture[.].*"})
    if mode == "keyboard" then
      enter("Discard this queued draft.")
      device:tap_on(send)
      device:assert_visible({css = rows, text = ".*Discard this queued draft[.].*"})
      enter("This draft stays unsent.")
      device:assert_visible({css = "body[data-wf-queue-keyboard='done']"}, {timeout = 30000})
    elseif mode == "keyboard-edit" then
      enter("This draft stays unsent.")
      revise("^Steer this fixture[.]$")
      device:assert_visible({css = "body[data-wf-queue-keyboard='revising']"}, {timeout = 30000})
      revise("^Steer this fixture[.] Revised[.]$", nil, " Again.")
      device:assert_visible({css = "body[data-wf-queue-keyboard='done']"}, {timeout = 30000})
    elseif mode == "edit" then
      enter("Discard this queued draft.")
      device:tap_on(send)
      device:assert_visible({css = rows, text = ".*Discard this queued draft[.].*"})
      device:tap_on({css = "button[aria-label='Collapse queue']"})
      device:assert_not_visible({css = rows})
      device:tap_on({css = "button[aria-label='Expand queue']"})
      local second = rows .. ":nth-of-type(2)"
      device:assert_visible({css = rows .. ":nth-of-type(1)", text = ".*Steer this fixture[.].*"})
      device:assert_visible({css = second, text = ".*Discard this queued draft[.].*"})
      device:tap_on({css = second})
      device:tap_on({css = second .. " button[aria-label='Edit']"})
      revise("^Discard this queued draft[.]$", "^Discard this queued draft[.] Revised[.]$")
      device:tap_on({css = second .. " button[aria-label='Save edit']"})
      device:assert_visible({css = second, text = ".*Discard this queued draft[.] Revised[.].*"})
      device:tap_on({css = second .. " button[aria-label='Delete']"})
      device:assert_not_visible({css = second})
      device:tap_on({css = rows .. " button[aria-label='Edit']"})
      revise("^Steer this fixture[.]$", followup.text)
      device:tap_on({css = rows .. " button[aria-label='Save and steer']"})
      device:assert_not_visible({text = "^Discard this queued draft[.] Revised[.]$"})
    else
      enter("This draft stays unsent.")
      device:tap_on({css = rows, text = ".*Steer this fixture[.].*"})
      device:tap_on({css = rows .. " button[aria-label='Steer']"})
      device:assert_visible({css = editor.css, text = "^This draft stays unsent[.]$"})
    end
  end
  verify()
end)
