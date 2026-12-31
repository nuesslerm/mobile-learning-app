--[[---
timeout: 360
features: reader
---]]
local function mark(name)
 local f=assert(io.open(env.out.."/"..name, "w"))
 f:write(tostring(now_ms()))
 f:close()
end
local function take(s) device:take_screenshot(env.out.."/harness/"..s..".png") end
local function tap(id) device:tap_on({id=id}) end
local function see(id,ms) device:extended_wait_until{visible={id=id},timeout=ms or 12000} end
local function waitfile(s,ms)
 return device:extended_wait_until{timeout=ms,condition=function()
  local f=io.open(env.out.."/"..s, "r")
  if not f then return false end
  local result=f:read("*a")
  f:close()
  return result
 end}
end
-- Given a paired Reader and a separate native CMLA test sender.
if env.entry=="return" then
 device:open_link(fixtures:launch(env.APP_URL),{relaunch=true})
 assert(fixtures:wait_until_paired(45000))
elseif env.entry=="close" then
 tap("ReaderCloseHistory")
end
see("LandscapeReader",45000)
if env.entry=="return" then see("ReaderSources",30000) end
take("before")
-- When two original views of this browser task arrive through the sender.
local review=dofile("docs/plans/rca-reader/captures/journeys/review/scroll.lua")
for i=1,2 do
 mark("ready"..i)
 local settled=waitfile("settled"..i,93000)
 if settled=="complete" then
  local target="ReaderRevision-"..waitfile("revision"..i,5000)
  local state=device:extended_wait_until{timeout=30000,condition=function()
   if device:get_element({id=target}) then return "shown" end
   local status=device:get_element({id="ReaderStatus"})
   if status and (status.text=="View update" or device:get_element({text=".*View update.*"})) then
    return "pending"
   end
   return false
  end}
  if state=="pending" then
   take("pending"..i)
   tap("ReaderStatus")
  end
  see(target,30000)
  see("ReaderExplanation",30000)
 end
 take("after"..i)
 mark("seen"..i)
 if settled=="complete" then review(i.."-",take) end
end
-- Then inspect the selected source group and reopen its saved discussion in ordinary chat.
tap("ReaderSources")
see("ReaderSourceList")
take("sources")
if waitfile("outcome",5000)=="chat" then
 tap("ReaderFullProblem")
 take("statement")
 tap("ReaderFullProblem")
end
if waitfile("outcome",5000)=="chat" then
 tap("ReaderContinue")
 tap("ReaderChat")
 see("MobileT3Header",35000)
 take("chat-open")
 local p=waitfile("phrase",5000)
 if p and p~="skip" then
  device:extended_wait_until{visible={text=".*"..p..".*"},timeout=12000,optional=true}
 end
 take("chat")
 device:swipe("57%,32%","57%,70%",{duration=450})
 take("chat-detail")
 mark("opened")
end
