--[[---
timeout: 220
features: reader
---]]
-- Given a fresh local Reader, when opening an isolated study replay, then both panes finish rendering.
device:open_link(fixtures:launch(env.APP_URL),{relaunch=true})
assert(fixtures:wait_until_paired(45000))
device:extended_wait_until{visible={id="ReaderStart"},timeout=50000}
for _,id in ipairs({"ReaderStart","ReaderPair","ReaderAddress","ReaderInvite","ReaderConnect"}) do
  device:tap_on({id=id})
end
fixtures:assert_queue_empty("clipboard")
device:extended_wait_until{visible={id="ReaderCode"},timeout=20000}
-- Given a settled answer, when reading it on the device, then preserve the first frame and show the rest.
local review=dofile("docs/plans/rca-reader/captures/journeys/review/scroll.lua")
local function take(s) device:take_screenshot(env.out.."/"..s..".png") end
device:extended_wait_until{visible={id="ReaderExplanation"},timeout=30000}
take("answer")
review("answer-",take)
