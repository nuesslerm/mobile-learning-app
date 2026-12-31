--[[---
platform: ios
timeout: 480
features: reader
---]]
local function see(id)
 return device:extended_wait_until{visible={id=id},timeout=12000}
end
local function tap(id)
 device:tap_on({id=id})
end
local function snap(s) device:take_screenshot(env.out.."/"..s..".png") end

-- Given one microphone occurrence, when upload and the capture receipt are interrupted, then a single solution can be restored.
local before=#fixtures:report().history
local clip=fixtures:speech("Given a list of integers, return the largest number. You may assume the list is not empty.")
local id=fixtures:upload("microphone",{path=clip,speed=1.5})
tap("ReaderToggle")
tap("ReaderAdd")
tap("ReaderMode-new")
tap("ReaderDictate")
fixtures:wait(id,"consumed")
fixtures:wait(id,"finished",25000)
snap("loss-played")
tap("ReaderDictate")
device:extended_wait_until{not_visible={id="ReaderCapture"},timeout=12000}
snap("loss-send")
device:extended_wait_until{visible={text=".*[Ll]argest.*"},timeout=60000}
see("ReaderCode-.+")
snap("loss-code")
assert(#fixtures:report().history==before+1)
device:open_link(fixtures:launch(env.APP_URL),{relaunch=true})
assert(fixtures:wait_until_paired(55000))
device:extended_wait_until{visible={text=".*[Ll]argest.*"},timeout=90000}
see("ReaderCode-.+")
tap("ReaderSources")
device:extended_wait_until{visible={text=".*[Ll]argest.*"},timeout=12000}
snap("loss-source")
assert(#fixtures:report().history==before+1)
fixtures:assert_queue_empty()
