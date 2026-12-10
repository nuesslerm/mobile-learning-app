--[[---
platform: ios
timeout: 400
features: coding-agent
---]]
-- The agent's edge mascot on the iOS Simulator: tapping it opens and closes the agent layer, a drag carries it to the
-- other edge at the height it was dropped, and that edge and height survive a relaunch.
-- Run with the Appium driver: on Xcode 27 the idb HID path reports taps that never reach the app. The mascot is matched by
-- its accessibility label, which reads "Open the agent. Agent <status>".
-- wf ios test e2e/agent-mascot-ios.lua --driver appium --device <UDID> --env base=exp://u.expo.dev/<projectId>/group/<group>
local base = env.base
assert_true(base, "pass --env base=<update link>")
local out = env.out or ".agents/tmp/runs/agent-mascot-ios"
os.execute("mkdir -p " .. out)

local function mascot()
  local found = device:assert_visible({text='Open the agent.*'}, {timeout=30000})
  return found.bounds
end

local function edge(bounds)
  local width = device:get_device_state('screen').width
  return bounds.cx < width / 2 and 'left' or 'right'
end

local start_edge

run_flow("given the app opens, the mascot is docked at an edge", function()
  -- A relaunch: the same link on a running Expo Go only brings back the screen it was on.
  device:open_link(base, {relaunch=true})
  device:assert_visible({text='Category'}, {timeout=120000})
  start_edge = edge(mascot())
  device:take_screenshot(out .. "/docked-" .. start_edge .. ".png")
end)

run_flow("when the mascot is tapped, then the agent layer opens, and a second tap closes it", function()
  local box = mascot()
  device:tap_on({point=string.format('%d,%d', box.cx, box.cy)})
  device:assert_visible({text='Feed'}, {timeout=15000})
  device:take_screenshot(out .. "/layer-open.png")
  device:tap_on({point=string.format('%d,%d', box.cx, box.cy)})
  device:assert_visible({text='Category'}, {timeout=15000})
end)

local dropped_y

run_flow("when the mascot is dragged across, then it docks at the other edge at the drop height", function()
  local box = mascot()
  local width = device:get_device_state('screen').width
  local to_x = start_edge == 'right' and 60 or width - 60
  dropped_y = start_edge == 'right' and 600 or 420
  device:swipe(string.format('%d,%d', box.cx, box.cy), string.format('%d,%d', to_x, dropped_y), {duration=1500})
  local after = device:extended_wait_until{condition=function()
    local found = device:get_element({text='Open the agent.*'})
    return found and edge(found.bounds) ~= start_edge and math.abs(found.bounds.cy - dropped_y) < 60 and found.bounds
  end, timeout=5000, optional=true, label='the mascot settled at the other edge'} or mascot()
  assert_true(edge(after) ~= start_edge, "the mascot stayed at the " .. start_edge .. " edge")
  assert_true(math.abs(after.cy - dropped_y) < 60, "docked at y " .. after.cy .. ", dropped at " .. dropped_y)
  device:take_screenshot(out .. "/dragged.png")
end)

run_flow("when the app relaunches, then the mascot is back where it was dropped", function()
  device:open_link(base, {relaunch=true})
  device:assert_visible({text='Category'}, {timeout=120000})
  local box = mascot()
  assert_true(edge(box) ~= start_edge, "the edge was not kept across a relaunch")
  assert_true(math.abs(box.cy - dropped_y) < 60, "the height was not kept across a relaunch")
  device:take_screenshot(out .. "/relaunched.png")
end)
