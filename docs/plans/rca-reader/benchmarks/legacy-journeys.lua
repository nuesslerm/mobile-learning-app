--[[---
timeout: 100
---]]
local function has(sel,text)
  device:extended_wait_until{visible={css=sel},timeout=6000}
  local actual=device:get_element({css=sel}).text
  assert(actual:find(text,1,true),actual.." lacks "..text)
end
local function snap(s)
  device:take_screenshot(env.out..'/'..s..'.png')
end
local function see(sel)
  device:scroll_until_visible{element={css=sel},direction='DOWN',timeout=6500}
end
-- Given masked journeys without a benchmark name, when using a historical link, then use the same test and recording controls.
device:open_link(env.url..'/redacted/trends.html?journeys=1&filter-device=ios#history')
has('h1','Other Reader journeys')
local link='.bench-list tbody tr:first-child td:last-child a'
see(link)
snap('journeys')
device:tap_on({css=link})
has('h1','Reader journeys')
see(link)
has(link,'Replay')
snap('tests')
device:tap_on({css=link})
has('#mask','Public copy')
snap('replay')
device:tap_on({css='#back'})
has('.bench-list a[aria-current=true]','Replay')
snap('back')
