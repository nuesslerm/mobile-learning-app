--[[---
platform: android
timeout: 300
features: coding-agent
---]]
-- The agent dock on Android: the edge mascot opens the layer, and the system Back key closes it before the app does. A Back that
-- the dock does not catch leaves Expo Go for the launcher, so the Library screen is the proof it stayed.
-- wf android test e2e/agent-dock-android.lua --env base=exp://u.expo.dev/<projectId>/group/<group>/--
local base = env.base
assert_true(base, "pass --env base=<update link>")
local out = env.out or ".agents/tmp/runs/agent-dock-android"
os.execute("mkdir -p " .. out)

run_flow("open the app and the dock", function()
  device:open_link(base)
  device:assert_visible({text='Library'}, {timeout=90000})
  device:tap_on({id='AgentMascot'})
  device:assert_visible({id='AgentLayerHandle'}, {timeout=15000})
  device:take_screenshot(out .. "/layer-open.png")
end)

run_flow("Back closes the layer and keeps the app", function()
  device:back()
  os.execute("sleep 1")
  device:assert_visible({text='Library'}, {timeout=15000})
  device:take_screenshot(out .. "/after-back.png")
end)

run_flow("the layer opens again and Back closes it again", function()
  device:tap_on({id='AgentMascot'})
  device:assert_visible({id='AgentLayerHandle'}, {timeout=15000})
  device:back()
  os.execute("sleep 1")
  device:assert_visible({text='Library'}, {timeout=15000})
end)
