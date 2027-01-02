--[[---
timeout: 110
---]]
local function see(sel)
  device:extended_wait_until{visible={css=sel},timeout=8000}
end
local function has(sel,text)
  see(sel)
  local actual=device:get_element({css=sel}).text
  assert(actual:find(text,1,true),actual..' lacks '..text)
end
local function tap(sel)
  see(sel)
  device:tap_on({css=sel})
end
local function clock()
  local s=device:get_element({css='#time'}).text
  return assert(tonumber(s:match('([%d%.%-]+)')))
end
local function snap(s) device:take_screenshot(env.out..'/'..s..'.png') end
local function swipe(sel,dx)
  local b=device:get_element({css=sel}).bounds
  local function at(x) return math.floor(x)..','..math.floor(b.cy) end
  device:swipe(at(b.cx),at(b.cx+dx),{duration=650})
end
-- Given a masked iOS recording, when seeking with touch, then the trace and clock follow the gesture.
device:open_link(env.url..'/redacted/rca.html?entry=mobile&speed=2#run-b019eaf34e28497c')
see('#play:enabled')
tap('#metrics button:first-child')
has('#time','6.27')
snap('initial')
swipe('#frame',100)
local later=clock()
assert(later>16,later)
snap('drag')
swipe('#frame',-76)
assert(clock()<later-7,clock())
tap('#play')
local before=clock()
device:extended_wait_until{condition=function() return clock()>before+1 end,timeout=5500}
tap('#play')
has('#play','Play')
snap('pause')
local final=clock()
device:scroll_until_visible{element={css='#position'},direction='DOWN',timeout=8000}
has('#position',string.format('%.2f',final))
has('#calls','5 calls')
has('#eventsCount','50 events')
snap('chart')
