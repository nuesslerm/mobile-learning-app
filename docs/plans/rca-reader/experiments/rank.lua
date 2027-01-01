-- Given a measured study, when comparing settings, then ranks lead to matching trials.
local function wait(sel)
  device:extended_wait_until{visible={css=sel},timeout=12000}
end
device:open_link(env.url.."/trends.html?study=screen#experiments")
wait(".study-grid")
device:take_screenshot(env.out.."/frame.png")
local row="#study-ranks tbody tr:nth-child(9)"
device:scroll_until_visible{element={css=row},direction="DOWN",visibility_percentage=80,timeout=14000}
device:take_screenshot(env.out.."/rank.png")
local link="#study-ranks tbody tr:first-child a"
local name=device:get_element({css=link}).text
device:tap_on({css=link})
wait(".study-grid")
device:tap_on({css="tbody tr:first-child a"})
wait(".study-detail")
assert(device:get_element({css=".study-detail"}).text:find("CLI complete",1,true))
assert(device:get_element({css=".study-detail"}).text:find(name:match("^(%S+)"),1,true))
device:tap_on({css=".back"})
wait(".study-grid")
assert(not device:get_element({css=".study-detail"}))
