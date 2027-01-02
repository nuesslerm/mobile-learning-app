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
device:scroll_until_visible{element={css=link},direction="UP",visibility_percentage=75,timeout=14000}
device:tap_on({css=link})
wait(".study-grid")
local inspect=".sheet tbody tr:first-child a:last-child"
device:scroll_until_visible{element={css=inspect},direction="DOWN",visibility_percentage=75,timeout=14000}
device:tap_on({css=inspect})
wait(".study-detail")
local meta=".run-meta summary"
device:scroll_until_visible{element={css=meta},direction="DOWN",visibility_percentage=75,timeout=14000}
device:tap_on({css=meta})
assert(device:get_element({css=".study-detail"}).text:find("CLI complete",1,true))
assert(device:get_element({css=".answer-grid"}).text:find("Explanation",1,true))
device:scroll_until_visible{element={css=".back"},direction="UP",visibility_percentage=75,timeout=14000}
device:tap_on({css=".back"})
wait(inspect)
assert(not device:get_element({css=".study-detail"}))
