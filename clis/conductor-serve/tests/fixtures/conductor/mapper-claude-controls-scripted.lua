local home = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")
if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then
  home.open()
else
  dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")
end

local chats = "[role='tablist'] div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local first = chats .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"
local second = chats .. " ~ div.contents > button[role='tab']"
local sol = "^GPT-5[.]6 Sol.*"
local sonnet = "^Sonnet 4[.]6.*"
local opus = "^Opus 5[.]5.*"
local add = {css = "button[aria-label='Add']"}
local fast = {text = "^Fast$"}

local function choose(current, target)
  device:tap_on({text = current})
  device:tap_on({text = target})
  device:assert_not_visible({text = "^Add models$"})
  device:assert_visible({text = target})
end

local function send(prompt, index)
  device:tap_on({css = "[data-testid='composer-input'][data-wf-composer-ready]"})
  device:input_text(prompt)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture verified control " .. index .. "[.]$"}, {timeout = 30000})
end

run_flow("Given Sonnet in an empty tab, when toggling Plan around two sends, then both replies stay in the original chat", function()
  device:tap_on({css = first})
  choose(sol, sonnet)
  device:tap_on(add)
  device:tap_on({text = "^Plan mode(\\s.*)?$"})
  device:tap_on(add)
  device:assert_visible({text = "^Exit plan mode(\\s.*)?$"})
  device:press_key("Escape")
  send("Plan first.", 1)
  device:tap_on(add)
  device:tap_on({text = "^Exit plan mode(\\s.*)?$"})
  device:tap_on(add)
  device:assert_visible({text = "^Plan mode(\\s.*)?$"})
  device:press_key("Escape")
  send("Default next.", 2)
  device:assert_visible({css = first .. "[aria-selected='true']"})
  device:assert_visible({text = "^Fixture verified control 1[.]$"})
end)

run_flow("Given Sonnet and Opus in the catalog, when comparing Fast support and sending on Opus, then both replies stay in the selected tab", function()
  device:tap_on({css = second})
  choose(sol, sonnet)
  device:tap_on({text = sonnet})
  device:assert_visible({css = "[role='menuitemcheckbox'][aria-disabled='true']", text = "^Fast$"})
  device:press_key("Escape")
  choose(sonnet, opus)
  device:tap_on({text = opus})
  device:tap_on(fast)
  device:assert_visible(fast)
  device:press_key("Escape")
  send("Fast first.", 3)
  device:tap_on({text = opus})
  device:tap_on(fast)
  device:assert_visible(fast)
  device:press_key("Escape")
  send("Normal next.", 4)
  device:assert_visible({css = second .. "[aria-selected='true']"})
  device:assert_visible({text = "^Fixture verified control 3[.]$"})
end)
