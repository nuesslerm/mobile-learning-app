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
assert(device:get_element({css='.study-grid'}).text:find('/ 5 passed',1,true))
tap('tbody tr a')
wait('.study-detail')
assert(device:get_element({css='.study-detail'}).text:find('No linked recording',1,true))
tap('.back')
wait('.study-grid')
assert(not device:get_element({css='.study-detail'}))
