--[[---
timeout: 200
features: reader
---]]
-- Given the paired Reader, when its newer snapshot loads, then show the additional requirement.
device:open_link(fixtures:launch(env.APP_URL),{relaunch=true})
assert(fixtures:wait_until_paired(45000))
device:extended_wait_until{visible={text="View update"},timeout=30000}
device:tap_on({text="View update"})
device:extended_wait_until{visible={id="ReaderRevision-"..env.revision},timeout=30000}
-- Given a settled answer, when reading it on the device, then preserve the first frame and show the rest.
local review=dofile("docs/plans/rca-reader/captures/journeys/review/scroll.lua")
local function take(s) device:take_screenshot(env.out.."/"..s..".png") end
device:extended_wait_until{visible={id="ReaderExplanation"},timeout=30000}
take("answer")
review("answer-",take)
