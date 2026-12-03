dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")
local settings = dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-approval-settings.lua")

run_flow("Given a Codex draft, when inspecting Agents settings, then each provider shows its stock controls and Back restores the draft", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(ready, {timeout = 30000})
  device:tap_on(ready)
  device:input_text("Keep the tool approval fixture draft.")
  settings.open_settings("Agents")
  for _, provider in ipairs({
    {name = "Codex", labels = {"^Codex personality for new chats$", "^Codex executable path$", "^Codex config$"}},
    {name = "Claude Code", labels = {"^Authentication$", "^CLI not authenticated$"}},
    {name = "Cursor", labels = {"^No Cursor API key configured$"}},
    {name = "OpenCode", labels = {"^Install OpenCode$"}},
  }) do
    device:tap_on({css = "[role='tab']", text = "^" .. provider.name .. "$"})
    device:assert_visible({css = "[role='tab'][aria-selected='true']", text = "^" .. provider.name .. "$"})
    for _, label in ipairs(provider.labels) do
      device:assert_visible({text = label})
    end
  end
  settings.back_to_draft()
end)

run_flow("Given an unsent draft and loaded favorites, when using the provider setup buttons, then Back returns through Default models to the draft", function()
  for _, provider in ipairs({
    {name = "Cursor", status = "No Cursor API key configured"},
    {name = "OpenCode", status = "Install OpenCode"},
  }) do
    settings.open_models()
    local configure = {css = "button:not([inert] *)", text = "^Configure " .. provider.name .. "$"}
    device:assert_visible(configure, {timeout = 15000})
    device:tap_on(configure)
    device:assert_visible({css = "[role='tab'][aria-selected='true']", text = "^" .. provider.name .. "$"})
    device:assert_visible({css = "[role='tabpanel']", text = ".*" .. provider.status .. ".*"})
    device:tap_on({css = "button", text = "^Back$"})
    device:assert_visible({text = "^Default models$"})
    settings.back_to_draft()
  end
end)

run_flow("Given an unsent draft, when changing Account approval settings and canceling restart, then the selected defaults and draft are retained", function()
  settings.open_settings("Account")
  device:assert_visible({text = "^Codex tool approvals$"})
  device:assert_visible({text = "^Claude Code tool approvals$"})
  local codex = {css = "button[role='combobox']", text = "^Default$"}
  device:tap_on(codex)
  device:tap_on({css = "[role='option']", text = "^Always approve$"})
  device:tap_on({css = "button[role='combobox']", text = "^Always approve$"})
  device:tap_on({css = "[role='option']", text = "^Default$"})
  device:assert_visible(codex)
  device:tap_on({css = "#tool-approvals[aria-checked='false']"})
  local restart = {text = "Tool approval changes take effect the next time Conductor starts[.]"}
  device:assert_visible(restart)
  device:tap_on({text = "^Cancel$"})
  device:assert_not_visible(restart)
  device:assert_visible({css = "#tool-approvals[aria-checked='true']"})
  settings.back_to_draft()
end)
