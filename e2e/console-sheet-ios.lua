--[[---
platform: ios
timeout: 300
features: leetcode
---]]
-- The console button over a focused editor on the iOS Simulator: the sheet opens and stays, closing it gives the keyboard back.
-- wf ios test e2e/console-sheet-ios.lua --device <UDID> --env base=exp://u.expo.dev/<projectId>/group/<group>/--
local base = env.base
assert_true(base, "pass --env base=<update link>")
local out = env.out or ".agents/tmp/runs/console-sheet-ios"
os.execute("mkdir -p " .. out)

run_flow("open the editor", function()
  device:open_link(base .. "/leetcode/two-sum?visualCapture=1")
  device:assert_visible({id='ConsoleDock'}, {timeout=120000})
end)

run_flow("console over a focused editor", function()
  device:tap_on({id='ProblemEditorInput'})
  device:extended_wait_until{condition=function() return device:get_device_state('keyboard').visible end, timeout=10000, label='the keyboard opened for the focused editor'}
  device:tap_on({id='ConsoleBarOpen'})
  device:assert_visible({id='ConsoleFooterReset'}, {timeout=10000})
  device:take_screenshot(out .. "/sheet-open.png")
  device:tap_on({text='Close console'})
  device:assert_not_visible({id='ConsoleSheet'}, {timeout=10000})
  local back = device:extended_wait_until{condition=function() return device:get_device_state('keyboard').visible end, timeout=4000, optional=true, label='the keyboard came back'} ~= nil
  device:take_screenshot(out .. "/after-close.png")
  assert_true(back, "the keyboard did not come back after the sheet closed")
end)
