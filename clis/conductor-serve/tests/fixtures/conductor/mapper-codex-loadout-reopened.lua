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
