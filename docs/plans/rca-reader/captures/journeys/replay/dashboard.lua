--[[---
timeout: 110
---]]
-- Given the two redacted flight replays, when seeking, playing and switching, the clock and chart move with the recording.
local function tap(sel) device:tap_on({css=sel}) end
local function clock()
 local t=device:get_element({css='#time'})
 return assert(tonumber(t.text:match('([%d%.%-]+)s')))
end
local function shot(name) device:take_screenshot(env.out.."/"..name..".png") end
-- The newer web recording reopens history. Only the simulator recorded live model timings.
device:open_link(env.url.."#run-b019eaf34e28497c")
device:extended_wait_until{visible={css="#device",text="ios"},timeout=26000}
device:extended_wait_until{visible={css="#play:enabled"},timeout=26000}
assert(math.abs(clock())<0.001)
device:assert_visible({css="#original[href]"})
tap("#rows button:nth-child(5)")
assert(device:get_element({css='#detail'}).text:find('settled1'))
device:scroll_until_visible{element={css="#rows button:nth-child(23)"},direction="DOWN",timeout=5000}
tap("#rows button:nth-child(23)")
assert(math.abs(clock()-24.346)<0.001)
assert(device:get_element({css='#active'}).text:find("L3"))
assert(device:get_element({css='#detail'}).text:find("Approach 3"))
device:assert_visible({css="#unavailable"})
shot("first-text")
device:scroll_until_visible{element={css="#metrics button:last-child"},direction="UP",timeout=5000}
tap("#metrics button:last-child")
device:extended_wait_until{visible={css="#rows button.on"},timeout=6000}
assert(math.abs(clock()-29.77)<0.02)
shot("settled")
tap("#zoomIn")
local b=device:get_element({css="#frame"}).bounds
local function point(x,y) return math.floor(x)..","..math.floor(y) end
device:swipe(point(b.cx,b.cy),point(b.cx-180,b.cy),{duration=670})
device:extended_wait_until{condition=function() return math.abs(clock()-29.77)>2 end,timeout=4000}
shot("scrub")
tap("#metrics button:first-child")
assert(math.abs(clock()-6.268)<0.001)
tap("#metrics button:nth-child(2)")
local delta=clock()
assert(delta>6 and delta<7)
tap("#play")
device:extended_wait_until{condition=function() return clock()>delta+2 end,timeout=9000}
tap("#play")
shot("playing")
tap("#prev")
device:extended_wait_until{visible={css="#play:enabled"},timeout=18000}
device:assert_visible({css="#device",text="browser"})
tap("#rows button:last-child")
shot("web")
tap("#next")
device:extended_wait_until{visible={css="#play:enabled"},timeout=18000}
device:assert_visible({css="#device",text="ios"})
