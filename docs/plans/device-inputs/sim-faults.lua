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
-- Given an explicitly enabled simulator with a previous solution, when paired, then opening the menu requires no media.
device:open_link(fixtures:launch(env.APP_URL),{relaunch=true})
assert(fixtures:wait_until_paired(55000))
device:extended_wait_until{visible={id="ReaderCode-.+"},timeout=90000}
tap("ReaderToggle")
tap("ReaderAdd")
tap("ReaderMode-continue")
local function message(label)
 device:extended_wait_until{visible={text=".*"..label..".*"},timeout=12000}
end
fixtures:assert_queue_empty()
tap("ReaderDictate")
message("Missing device input")
snap("no-voice")
local function fault(source,button,input,label,proof)
 local id = fixtures:upload(source,input)
 tap(button)
 fixtures:wait(id,"consumed")
 fixtures:wait(id,input.error=="cancelled" and "cancelled" or "failed")
 message(label)
 snap(proof)
end
-- Given a good saved answer, when any of these inputs fail, then the menu stays open without submitting.
fault("microphone","ReaderDictate",{error="denied"},"Permission denied","no-access")
fault("camera","ReaderCamera",{error="unavailable"},"Device unavailable","no-camera")
fault("photos","ReaderPick",{error="cancelled"},"Capture cancelled","no-pick")
fault("clipboard","ReaderPaste",{text=""},"input was empty","no-text")
fault("camera","ReaderCamera",{path=env.invalid},"Could not read the media","no-image")
fault("microphone","ReaderDictate",{error="empty"},"input was empty","no-speech")
see("ReaderCode-.+")
-- Given two distinct recordings, when the first is cancelled, then only the second can be transcribed.
local clip=fixtures:speech("This question should never be submitted. Do we need an extra queue to hold all the intermediate results? Can you trace one example for me? I am still thinking and do not want you to send this question. Let me start again.")
local nextClip=fixtures:speech("Why do we need two pointers?")
local ids=fixtures:queue("microphone",{{path=clip,speed=0.35},{path=nextClip,delayMs=1500}})
tap("ReaderDictate")
fixtures:wait(ids[1],"consumed")
see("ReaderCancelRecording")
snap("recording")
tap("ReaderCancelRecording")
fixtures:wait(ids[1],"cancelled")
message("Recording cancelled")
snap("cancellation")
tap("ReaderDictate")
fixtures:wait(ids[2],"consumed")
snap("audio-delay")
fixtures:wait(ids[2],"finished",20000)
see("ReaderCancelRecording")
snap("recorded")
tap("ReaderDictate")
device:extended_wait_until{not_visible={id="ReaderCapture"},timeout=12000}
snap("audio-send")
fixtures:assert_queue_empty()
