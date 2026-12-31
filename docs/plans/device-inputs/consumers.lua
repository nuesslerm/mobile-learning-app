--[[---
timeout: 360
features: reader, coding-agent
---]]
local inputs=(env.inputs or "docs/plans/device-inputs/inputs").."/consumers/"
local function see(id)
 return device:extended_wait_until{visible={id=id},timeout=20000}
end
local function tap(id) device:tap_on({id=id}) end
local function snap(s) device:take_screenshot(env.out.."/"..s..".png") end
local function has(text,ms)
  device:extended_wait_until{visible={text=".*"..text..".*"},timeout=ms or 25000}
end
local function press(text)
  device:tap_on({text=text})
end
local function launch()
  device:open_link(fixtures:launch(env.APP_URL),{relaunch=true})
  assert(fixtures:wait_until_paired(45000))
end

if env.stage == "video" then
  -- Given a generated camera clip, when the device lab opens it, then a browser decoder plays every frame.
  local id=fixtures:upload("video", inputs.."camera.mp4")
  device:open_link(fixtures:launch(env.APP_URL.."?deviceVideo=1"),{relaunch=true})
  assert(fixtures:wait_until_paired(30000))
  device:extended_wait_until{visible={text="Check camera video"},timeout=15000}
  device:tap_on({text="Check camera video"})
  fixtures:wait(id,"consumed",10000)
  fixtures:wait(id,"finished",10000)
  device:extended_wait_until{visible={text="Played 1280 . 240"},timeout=12000}
  device:take_screenshot(env.out.."/video.png")
  fixtures:assert_queue_empty("video")
elseif env.stage == "reader" then
  -- Given a fresh tab, pair the reader with RCA and access the earlier solution.
  launch()
  see("ReaderStart")
  tap("ReaderStart")
  tap("ReaderPair")
  tap("ReaderAddress")
  tap("ReaderInvite")
  tap("ReaderConnect")
  fixtures:assert_queue_empty("clipboard")
  see("ReaderCode-.+")
  snap("restored-reader")
elseif env.stage == "chat" then
  -- Given a restored answer, paste the invitation into the normal Chat pairing screen.
  see("ReaderCode-.+")
  tap("ReaderSources")
  tap("ReaderContinue")
  tap("ReaderChat")
  has("Pair desktop")
  press("Pair desktop")
  has(".*[Pp]aste code instead")
  snap("chat-paste")
  press(".*[Pp]aste code instead")
  fixtures:wait(env.chat,"finished",25000)
  fixtures:assert_queue_empty("clipboard")
  see("MobileT3Header")
  has("[Tt]wo [Ss]um")
  snap("chat-solution")
  tap("skin-session-new-tab")
  see("skin-new-tab-terminal")
  snap("tabs")
  tap("skin-new-tab-terminal")
  has("Live input")
  snap("terminal")
elseif env.stage == "terminal" then
  local function action(title)
   device:tap_on({css='[aria-label="'..title..'"]'})
  end
  -- Given a real terminal, a supplied JPEG should be staged in the checkout and inserted without submitting.
  local photo=fixtures:upload("photos",{paths={env.image or inputs.."graph.jpg"}})
  action("Attach image")
  fixtures:wait(photo,"consumed",10000)
  fixtures:wait(photo,"finished",10000)
  has(".*jpg.*",18000)
  snap("terminal-image")
  -- Given a mono WAV, when recording finishes, dictation should return through real T3 transcription.
  local mic=fixtures:upload("microphone",env.wav or "e2e/voice/declare-an-empty-dictionary-called-visited.wav")
  action("Dictate")
  fixtures:wait(mic,"consumed",10000)
  fixtures:wait(mic,"finished",16000)
  snap("terminal-dictate")
  action("Finish dictation")
  has(".*[Dd]ictionary.*",19000)
  snap("terminal-words")
  fixtures:assert_queue_empty()
  -- Given no queued clipboard input, the terminal must show a failure before recovering on a fresh paste.
  press("Paste")
  has("Missing device input for clipboard")
  snap("terminal-missing")
  local id=fixtures:upload("clipboard",{text=" user note 142"})
  press("Paste")
  fixtures:wait(id,"finished",10000)
  device:extended_wait_until{not_visible={text=".*Missing device input.*"},timeout=5000}
  fixtures:assert_queue_empty()
  has("user note 142",10000)
  snap("terminal-paste")
else
  error("Select a stage from video, reader, chat or terminal.")
end
