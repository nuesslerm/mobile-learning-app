local draft = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")
if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then
  draft.open()
else
  dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")
end

local model = {text = "^GPT-5[.]6 Sol.*"}
local fast = {text = "^Fast$"}
local add_models = {text = "^Add models$"}

run_flow("Given a ready Codex chat, when opening composer controls, then the menus and Fast toggle work", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:tap_on(model)
  device:assert_visible({text = "^Effort.*"})
  device:tap_on(fast)
  device:assert_visible(add_models)
  device:tap_on(fast)
  device:assert_visible(add_models)
  device:press_key("Escape")
  device:assert_not_visible(add_models)

  local add = {css = "button[aria-label='Add']"}
  device:tap_on(add)
  for _, label in ipairs({"Add attachment", "Plan mode", "Link workspaces"}) do
    device:assert_visible({text = "^" .. label .. "(\\s.*)?$"})
  end
  device:press_key("Escape")
  device:assert_not_visible({text = "^Add attachment(\\s.*)?$"})

  local context = {css = "button[aria-label='Context usage']"}
  device:tap_on(context)
  device:assert_visible({text = "^Context$"})
  device:assert_visible({text = "^Limits$"})
  device:tap_on(context)
  device:assert_not_visible({text = "^Limits$"})
end)

run_flow("Given a multiline draft, when opening Default models and going back, then the draft stays in the same chat", function()
  draft.enter()
  draft.verify()
  device:tap_on(model)
  device:tap_on(add_models)
  device:assert_visible({text = "^Default models$"})
  for _, control in ipairs({"Codex", "Claude Code", "Configure Cursor", "Configure OpenCode"}) do
    device:assert_visible({text = "^" .. control .. "$"})
  end
  device:tap_on({css = "button", text = "^Back$"})
  draft.verify()
  device:assert_visible(model)
end)
