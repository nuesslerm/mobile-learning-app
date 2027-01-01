--[[---
timeout: 110
---]]
local function tap(sel) device:tap_on({css=sel}) end
local function clock()
 local t=device:get_element({css='#time'})
 return assert(tonumber(t.text:match('([%d%.%-]+)s')))
end
-- Given a phone viewport, when scrolling vertically across the film and chart, then the selected model timing stays put.
local function shot(name) device:take_screenshot(env.out.."/"..name..".png") end
-- The newer web recording reopens history. Only the simulator recorded live model timings.
device:open_link(env.url.."#run-b019eaf34e28497c")
device:extended_wait_until{visible={css="#device",text="ios"},timeout=26000}
device:extended_wait_until{visible={css="#play:enabled"},timeout=26000}
assert(math.abs(clock())<0.001)
device:assert_visible({css="#original[href]"})
device:scroll_until_visible{element={css="#rows button:nth-child(5)"},direction="DOWN",timeout=6000}
tap("#rows button:nth-child(5)")
assert(device:get_element({css='#detail'}).text:find('settled1'))
shot("wait")
device:scroll_until_visible{element={css="#rows button:nth-child(23)"},direction="DOWN",timeout=7000}
tap("#rows button:nth-child(23)")
assert(math.abs(clock()-24.346)<0.001)
device:scroll_until_visible{element={css="#active"},direction="UP",timeout=7000}
assert(device:get_element({css='#active'}).text:find("L3"))
shot("first")
