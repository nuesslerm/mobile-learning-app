-- Given matching inputs, when comparing settings, then calls have evidence or a clear absence.
local function wait(sel)
  device:extended_wait_until{visible={css=sel},timeout=6500}
end
local function tap(sel)
  wait(sel)
  device:tap_on({css=sel})
end
device:open_link(env.url.."/trends.html")
tap('a[href$="#experiments"]')
wait('.study-grid')
device:take_screenshot(env.out.."/frame.png")
assert(device:get_element({css='.study-grid'}).text:find('5 matched pairs',1,true))
local inspect='.sheet tbody tr:first-child a:last-child'
device:scroll_until_visible{element={css=inspect},direction='DOWN',visibility_percentage=75,timeout=14000}
tap(inspect)
wait('.study-detail')
local meta='.run-meta summary'
device:scroll_until_visible{element={css=meta},direction='DOWN',visibility_percentage=75,timeout=14000}
tap(meta)
assert(device:get_element({css='.study-detail'}).text:find('No linked recording',1,true))
device:scroll_until_visible{element={css='.back'},direction='UP',visibility_percentage=75,timeout=14000}
tap('.back')
wait(inspect)
assert(not device:get_element({css='.study-detail'}))
