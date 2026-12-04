--[[---
platform: ios
timeout: 300
features: leetcode
---]]
-- The console button over a focused editor on the iOS Simulator: the sheet opens and stays, closing it gives the keyboard back.
-- iOS exposes no testIDs here, so the steps match visible text.
-- wf ios test e2e/console-sheet-ios.lua --device <UDID> --env base=exp://u.expo.dev/<projectId>/group/<group>/--
local base = env.base
assert_true(base, "pass --env base=<update link>")
local out = env.out or ".agents/tmp/runs/console-sheet-ios"
os.execute("mkdir -p " .. out)

run_flow("open the editor", function()
  device:open_link(base .. "/leetcode/two-sum?visualCapture=1")
  device:assert_visible({text='Console'}, {timeout=120000})
end)

run_flow("console over a focused editor", function()
  device:tap_on({point='50%,25%'})
  os.execute("sleep 2")
  assert_true(device:get_device_state('keyboard').visible, "no keyboard with the editor focused")
  device:tap_on({text='Console'})
  os.execute("sleep 2")
  device:assert_visible({text='Testcase'}, {timeout=10000})
  device:take_screenshot(out .. "/sheet-open.png")
  device:tap_on({text='Close console'})
  device:assert_not_visible({text='Testcase'}, {timeout=10000})
  local back = false
  for _ = 1, 8 do
    if device:get_device_state('keyboard').visible then back = true break end
    os.execute("sleep 0.5")
  end
  device:take_screenshot(out .. "/after-close.png")
  assert_true(back, "the keyboard did not come back after the sheet closed")
end)
