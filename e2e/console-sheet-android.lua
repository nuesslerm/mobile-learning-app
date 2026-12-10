--[[---
platform: android
timeout: 300
features: leetcode
---]]
-- The console sheet on Android: its footer clears the navigation bar, the case chips scroll by finger, and a sheet closed over a
-- focused editor gives the keyboard back.
-- wf android test e2e/console-sheet-android.lua --env base=exp://u.expo.dev/<projectId>/group/<group>/--
local base = env.base
assert_true(base, "pass --env base=<update link>")
local out = env.out or ".agents/tmp/runs/console-sheet-android"
os.execute("mkdir -p " .. out)
local function bounds(id) local e = device:get_element({id=id}); return e and e.bounds or nil end

run_flow("open the editor", function()
  device:open_link(base .. "/leetcode/two-sum")
  device:assert_visible({id='ConsoleDock'}, {timeout=90000})
end)

run_flow("footer clears the navigation bar", function()
  device:tap_on({id='ConsoleBarOpen'})
  device:assert_visible({id='ConsoleFooterReset'}, {timeout=10000})
  device:take_screenshot(out .. "/sheet-open.png")
  local reset, screen = bounds('ConsoleFooterReset'), device:get_device_state('screen')
  log(("footer bottom %d of screen %d"):format(reset.bottom, screen.height))
  assert_true(reset.bottom <= screen.height - 40, "the footer sits under the navigation bar")
end)

run_flow("chips scroll by finger", function()
  for _ = 1, 4 do device:tap_on({id='ConsoleChipAdd'}) end
  local before = bounds('ConsoleChip-1')
  local row = bounds('ConsoleChipScroll')
  device:swipe(("%d,%d"):format(row.right - 60, (row.top + row.bottom) // 2), ("%d,%d"):format(row.left + 20, (row.top + row.bottom) // 2), {duration=400})
  local after = bounds('ConsoleChip-1')
  device:take_screenshot(out .. "/chips-scrolled.png")
  assert_true(not after or after.left < before.left - 20, "the chip row did not move")
end)

run_flow("focused editor gets its keyboard back", function()
  device:tap_on({text='Close console'})
  device:assert_not_visible({id='ConsoleSheet'}, {timeout=10000})
  device:tap_on({id='ProblemEditorInput'})
  device:extended_wait_until{condition=function() return device:get_device_state('keyboard').visible end, timeout=10000, label='the keyboard opened for the focused editor'}
  device:tap_on({id='ConsoleBarOpen'})
  device:assert_visible({id='ConsoleFooterReset'}, {timeout=10000})
  device:tap_on({text='Close console'})
  device:assert_not_visible({id='ConsoleSheet'}, {timeout=10000})
  device:take_screenshot(out .. "/after-close.png")
  local back = device:extended_wait_until{condition=function() return device:get_device_state('keyboard').visible end, timeout=4000, optional=true, label='the keyboard came back'} ~= nil
  assert_true(back, "the keyboard did not come back after the sheet closed")
end)
