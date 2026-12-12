local mode = os.getenv("WF_CONDUCTOR_FIXTURE_CODEX_LOADOUT")
if mode == "reorder" then
  run_flow("Given Terra is the default, when the workspace reopens, then the Terra transcript and original Sol draft stay separate", function()
    device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
    device:tap_on({text = "Home"})
    local workspace = "a[data-testid='left-sidebar-workspace-item']"
    if not device:get_element({css = workspace}) then
      device:tap_on({text = "conductor-fixture"})
    end
    device:tap_on({css = workspace})
    local reply = {text = "^Fixture used the Terra default[.]$"}
    device:assert_visible(reply)
    device:assert_visible({text = "^Use the reordered Terra default[.]$"})
    device:assert_visible({text = "^GPT-5[.]6 Terra.*$"})
    local chat = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
    device:tap_on({css = "[role='tablist'] :nth-child(2 of " .. chat .. ") > button[role='tab']"})
    device:assert_visible({id = "composer-input", text = "^Keep this Sol draft[.]$"})
    device:assert_visible({text = "^GPT-5[.]6 Sol.*$"})
    device:assert_not_visible(reply)
    device:tap_on({css = "[role='tablist'] :nth-child(3 of " .. chat .. ") > button[role='tab']"})
    device:assert_visible(reply)
  end)
  return
end
if mode == "replace-model" or mode == "replace-agent" or mode == "effort-fast" or mode == "share" then
  run_flow("Given a saved loadout edit, when reopening after restart, then its chat state remains", function()
    device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
    device:tap_on({text = "Home"})
    local workspace = "a[data-testid='left-sidebar-workspace-item']"
    if not device:get_element({css = workspace}) then
      device:tap_on({text = "conductor-fixture"})
    end
    device:tap_on({css = workspace})
    if mode == "replace-agent" or mode == "share" then
      local draft = {id = "composer-input", text = "^Keep this Sol draft[.]$"}
      device:assert_visible(draft)
      device:tap_on({text = "^GPT-5[.]6 Sol.*$"})
      if mode == "share" then
        device:assert_visible({text = "^GPT-5[.]6 Terra.*$"})
      else
        device:assert_visible({text = "^Fable 5[.]2.*$"})
        device:assert_not_visible({text = "^GPT-5[.]6 Terra.*$"})
      end
      device:press_key("Escape")
      device:assert_visible(draft)
    else
      device:assert_visible({text = "^Keep this Sol draft[.]$"})
      device:assert_visible({text = "^Fixture used the edited loadout[.]$"})
      local model = mode == "replace-model" and "Luna" or "Terra"
      device:assert_visible({text = "^GPT-5[.]6 " .. model .. ".*$"})
    end
  end)
  return
end

if os.getenv("WF_CONDUCTOR_FIXTURE_CODEX_LOADOUT") == "remove" then
  run_flow("Given Terra was removed, when reopening after restart, then the original Sol draft and only its favorite remain", function()
    device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
    device:tap_on({text = "Home"})
    local workspace = "a[data-testid='left-sidebar-workspace-item']"
    if not device:get_element({css = workspace}) then
      device:tap_on({text = "conductor-fixture"})
    end
    device:tap_on({css = workspace})
    local draft = {id = "composer-input", text = "^Keep this Sol draft[.]$"}
    device:assert_visible(draft)
    device:tap_on({text = "^GPT-5[.]6 Sol.*$"})
    device:assert_not_visible({text = "^GPT-5[.]6 Terra.*$"})
    device:assert_visible({text = "^Add models$"})
    device:press_key("Escape")
    device:assert_visible(draft)
  end)
  return
end

if os.getenv("WF_CONDUCTOR_FIXTURE_CODEX_LOADOUT") == "shortcut" then
  run_flow("Given the original chat used both loadouts, when reopening after restart, then both prompts and replies remain", function()
    device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
    device:tap_on({text = "Home"})
    local workspace = "a[data-testid='left-sidebar-workspace-item']"
    if not device:get_element({css = workspace}) then
      device:tap_on({text = "conductor-fixture"})
    end
    device:tap_on({css = workspace})
    for _, text in ipairs({
      "^Use the first loadout[.]$", "^Fixture used Sol[.]$",
      "^Use the second loadout[.]$", "^Fixture used Terra[.]$",
    }) do
      device:assert_visible({text = text}, {timeout = 30000})
    end
  end)
else
  dofile("clis/conductor-serve/tests/fixtures/conductor/stream-history.lua")
end
device:assert_visible({text = "^GPT-5[.]6 Terra.*$"})
