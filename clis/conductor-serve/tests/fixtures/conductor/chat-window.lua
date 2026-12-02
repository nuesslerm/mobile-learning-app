dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local tabGroup = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local first = {css = tabs .. " " .. tabGroup .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"}
local second = {css = tabs .. " " .. tabGroup .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
local composer = {id = "composer-input"}
local draft = "Reference draft in the second chat."

run_flow("Given two chats, when switching tabs, then the draft stays with its chat", function()
  device:tap_on(composer)
  device:input_text(draft)
  device:assert_visible({id = composer.id, text = draft})
  device:tap_on(first)
  device:assert_not_visible({id = composer.id, text = draft})
  device:tap_on(second)
  device:assert_visible({id = composer.id, text = draft})
end)

local function close_second_chat()
  local bounds = device:get_element(second).bounds
  local closePoint = string.format("%d,%d", math.floor(bounds.right - 10), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = closePoint})
  device:assert_not_visible(second)
  device:assert_visible({css = tabs .. " button[role='tab']"})
  device:assert_visible(composer)
end

local disconnected_issue_picker = dofile("clis/conductor-serve/tests/fixtures/conductor/disconnected-issue-picker.lua")
disconnected_issue_picker(draft)

run_flow("Given the second chat is active, when closing it, then the first composer remains", close_second_chat)

run_flow("Given a closed chat, when reopening it from history, then its tab returns", function()
  local recent = {text = "^(just now|[0-9]+[mhd] ago)$"}
  device:tap_on({point = "71%,7.5%"}, {label = "Open closed chat history"})
  device:assert_visible(recent)
  local ready = {css = "[data-wf-history-chat-ready]"}
  device:assert_visible(ready)
  local bounds = device:get_element(ready).bounds
  local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = center}, {label = "Reopen the closed chat"})
  device:assert_visible(second)
  device:assert_not_visible(recent)
  close_second_chat()
end)

run_flow("Given an idle Codex composer, when changing effort, then the model label shows Medium", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:tap_on({point = "25%,94.3%"}, {label = "Open model menu"})
  device:assert_visible({text = "Add models"})
  device:assert_visible({text = "Fast"})
  device:tap_on({text = "Effort"})
  device:tap_on({text = "Medium"})
  device:assert_visible({text = "GPT-5.6 Sol Medium"})
end)

run_flow("Given the composer add menu, when selecting Plan mode, then the menu closes", function()
  device:tap_on({point = "67.6%,94.3%"}, {label = "Open add menu"})
  device:assert_visible({text = "Add attachment"})
  device:assert_visible({text = "Link workspaces"})
  device:tap_on({text = "Plan mode"})
  device:assert_not_visible({text = "Add attachment"})
  device:assert_visible(composer)
end)

run_flow("Given the context control, when opening it, then context and usage are visible", function()
  device:tap_on({point = "65.5%,94.3%"}, {label = "Open context and usage"})
  device:assert_visible({text = "Context"})
  device:assert_visible({text = "Usage"})
  device:tap_on({point = "50%,42%"}, {label = "Dismiss context and usage"})
end)

run_flow("Given an empty composer, when typing /goal and removing its suffix, then the slash menu filters and expands", function()
  local goalHelp = {text = "Set the objective Codex should keep working toward"}
  local clearHelp = {text = "Close this tab and start a fresh chat"}
  device:tap_on(composer)
  device:input_text("/goal")
  device:assert_visible({id = composer.id, text = "^/goal$"})
  device:assert_visible(goalHelp)
  device:assert_not_visible(clearHelp)
  for _, prefix in ipairs({"/goa", "/go", "/g", "/"}) do
    device:press_key("Backspace")
    device:assert_visible({id = composer.id, text = "^" .. prefix .. "$"})
  end
  device:assert_visible(goalHelp)
  device:assert_visible(clearHelp)
  device:press_key("Backspace")
  device:assert_not_visible({id = composer.id, text = "^/$"})
  device:assert_not_visible(goalHelp)
end)

run_flow("Given an idle chat, when submitting /clear, then a fresh composer replaces it", function()
  local reset = {text = "Close this tab and start a fresh chat"}
  local active = {css = tabs .. " button[role='tab'][aria-selected='true']"}
  device:assert_visible(active)
  device:tap_on(composer)
  device:input_text("/clear")
  device:assert_visible(reset)
  device:tap_on(reset)
  device:assert_visible({id = composer.id, text = "/clear"})
  device:tap_on({id = "composer-send-button"})
  device:assert_visible(composer)
  device:assert_not_visible({id = composer.id, text = "/clear"})
  device:assert_visible(active)
end)
