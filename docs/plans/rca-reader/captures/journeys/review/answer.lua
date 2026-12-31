--[[---
timeout: 160
features: reader
---]]
-- Given a settled answer, when reading it on the device, then preserve the first frame and show the rest.
local review=dofile("docs/plans/rca-reader/captures/journeys/review/scroll.lua")
local function take(s) device:take_screenshot(env.out.."/"..s..".png") end
device:extended_wait_until{visible={id="ReaderExplanation"},timeout=30000}
take("answer")
review("answer-",take)
