local mode = os.getenv("WF_CONDUCTOR_FIXTURE_CODEX_LOADOUT")
if mode == "replace-model" or mode == "replace-agent" or mode == "effort-fast" then
  run_flow("Given a saved loadout edit, when reopening after restart, then its chat state remains", function()
    device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
    device:tap_on({text = "Home"})
    local workspace = "a[data-testid='left-sidebar-workspace-item']"
    if not device:get_element({css = workspace}) then
      device:tap_on({text = "conductor-fixture"})
    end
    device:tap_on({css = workspace})
    if mode == "replace-agent" then
      local draft = {id = "composer-input", text = "^Keep this Sol draft[.]$"}
      device:assert_visible(draft)
      device:tap_on({text = "^GPT-5[.]6 Sol.*$"})
      device:assert_visible({text = "^Fable 5[.]2.*$"})
      device:assert_not_visible({text = "^GPT-5[.]6 Terra.*$"})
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
