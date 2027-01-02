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
local function scrub(sel,dx,drag)
  local b=device:get_element({css=sel}).bounds
  local function at(x) return math.floor(x)..','..math.floor(b.cy) end
  if drag then device:drag(at(b.cx),at(b.cx+dx))
  else device:swipe(at(b.cx),at(b.cx+dx),{duration=650}) end
end
run_flow('Given two Flight submissions, when seeking in both directions, then the trace and video agree',function()
  device:open_link(env.url..'/rca.html?entry='..env.out:match('[^/]+$')..'&press=1#run-926ac579e3ab6083')
  see('#play:enabled')
  has('#time','30.94')
  has('#eventsCount','68 events')
  has('#calls','7 calls')
  has('#presses button:first-child','4/4')
  has('#presses button:last-child','3/4')
  has('#presses button:first-child','Incomplete')
  has('#presses button:last-child','Incomplete')
  snap('initial')
  tap('#presses button:last-child')
  has('#position','61.90')
  snap('followup')
  tap('#metrics button')
  has('#position','23.03')
  scrub('#frame',100,true)
  assert(clock()>32,clock())
  snap('drag')
  has('#verdict','Follow-up')
  scrub('#track',100)
  assert(clock()<31,clock())
  has('#verdict','First submission')
  snap('scroll')
  tap('#play')
  local now=clock()
  device:extended_wait_until{condition=function() return clock()>now+0.6 end,timeout=5500}
  tap('#play')
  has('#play','Play')
  snap('pause')
  tap('#zoomIn')
  tap('#fit')
end)
run_flow('Given an iOS run, when loading a shared speed, then the selected press and recording remain aligned',function()
  device:open_link(env.url..'/rca.html?speed=2#run-33ac0529fe6bbed4')
  see('#play:enabled')
  has('#eventsCount','160 events')
  has('#calls','10 calls')
  has('#position','265.72')
  has('#verdict','Passed')
  snap('ios')
end)
run_flow('Given a keyboard seek and speed change on each submission, then the actual media time agrees with the trace',function()
  device:open_link(env.url..'/playback-events.html')
  has('#verified','Both submissions passed')
  snap('keyboard')
end)
