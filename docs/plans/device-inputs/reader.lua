--[[---
timeout: 480
features: reader
---]]
local function see(id)
 return device:extended_wait_until{visible={id=id},timeout=30000}
end
local function tap(id)
 device:tap_on({id=id})
end
local function snap(s) device:take_screenshot(env.out.."/"..s..".png") end
local function has(text,ms)
  device:extended_wait_until{visible={text=".*"..text..".*"},timeout=ms or 40000}
end
local function gone(id)
  device:extended_wait_until{not_visible={id=id},timeout=45000}
end
local function capture(button,id)
  tap(button)
  fixtures:wait(id,"consumed",15000)
  fixtures:wait(id,"finished",25000)
  gone("ReaderCapture")
end
local function voice(id)
  tap("ReaderDictate")
  fixtures:wait(id,"consumed",15000)
  fixtures:wait(id,"finished",25000)
  see("ReaderCancelRecording")
  snap("voice-ready")
  tap("ReaderDictate")
  gone("ReaderCapture")
end
local function launch()
  device:open_link(fixtures:launch(env.APP_URL),{relaunch=true})
  assert(fixtures:wait_until_paired(55000))
end
local function code()
  device:extended_wait_until{visible={id="ReaderCode-.+"},timeout=65000}
end
local function file(name) return env.inputs.."/"..name end

if env.stage == "graph" then
  -- Given a clean reader and private RCA credentials staged in the clipboard queue, when launched, then the fixture invitation and RCA pairing remain independent.
  launch()
  device:extended_wait_until{visible={id="ReaderStart"},timeout=90000}
  tap("ReaderStart")
  tap("ReaderPair")
  tap("ReaderAddress")
  tap("ReaderInvite")
  tap("ReaderConnect")
  see("ReaderPick")
  fixtures:assert_queue_empty("clipboard")
  snap("connected3")
  -- Given a new problem, when the camera delivers the graph, then the generated solution and the original source are visible.
  capture("ReaderCamera",fixtures:upload("camera",file("problem.png")))
  snap("graph-incoming")
  code()
  has("[Gg]raph")
  snap("graph-code")
  tap("ReaderSources")
  has("Camera")
  snap("graph-source")
  fixtures:assert_queue_empty()
elseif env.stage == "speech" then
  -- Given the selected base answer, when the submitted recording is processing, then selecting another approach leaves its parent unchanged.
  tap("ReaderContinue")
  local mic=fixtures:upload("microphone",file("spoken.m4a"))
  tap("ReaderDictate")
  fixtures:wait(mic,"consumed",15000)
  fixtures:wait(mic,"finished",25000)
  snap("graph-recorded")
  tap("ReaderDictate")
  snap("graph-sending")
  tap("ReaderHistory")
  snap("graph-approaches")
  -- Some problems yield only a base approach. In that case select the incoming answer.
  local alternate=device:tap_on({id="ReaderApproach-[a-f0-9]{8}-.+"},{optional=true})
  if not alternate then tap("ReaderEntry-turn-.+-base") end
  snap("graph-moved")
  device:extended_wait_until{not_visible={id="ReaderDelivery"},timeout=40000}
  fixtures:assert_queue_empty()
  -- Given an acknowledged capture, when relaunched, then the saved path remains available.
  launch()
  code()
  snap("graph-reopened")
  tap("ReaderHistory")
  if alternate then
    tap("ReaderApproach-base")
    tap("ReaderNext")
  else
    tap("ReaderCloseHistory")
  end
  has("[Qq]ueue",45000)
  snap("graph-saved-question")
  tap("ReaderSources")
  has("[Qq]ueue")
  snap("graph-spoken-source")
elseif env.stage == "chat" then
  -- Given the restored transcript on the base path, when the normal chat opens, then the same question can be read on that saved thread.
  launch()
  code()
  tap("ReaderSources")
  has("[Qq]ueue")
  tap("ReaderContinue")
  tap("ReaderChat")
  has("Pair desktop",30000)
  snap("chat-unpaired")
  device:swipe("50%,68%","50%,21%",{duration=310})
  snap("chat-button")
  device:tap_on({text="Pair desktop"})
  has(".*[Pp]aste code instead",20000)
  device:tap_on({text=".*[Pp]aste code instead"})
  fixtures:wait(env.chat,"finished",25000)
  see("MobileT3Header")
  has("[Qq]ueue",50000)
  snap("chat-live")
  device:swipe("57%,32%","57%,70%",{duration=450})
  snap("chat-answer")
  device:swipe("57%,32%","57%,62%",{duration=490})
  snap("thread-walkthrough")
  device:swipe("57%,32%","57%,64%",{duration=490})
  snap("thread-transcript")
elseif env.stage == "camera" then
  -- Given two answers, when a photographed request targets the earlier answer, then the original later answer is still reachable.
  launch()
  code()
  has("[Qq]ueue")
  tap("ReaderPrevious")
  snap("graph-earlier")
  tap("ReaderSources")
  tap("ReaderContinue")
  capture("ReaderCamera",fixtures:upload("camera",file("photographed.png")))
  gone("ReaderDelivery")
  snap("graph-fork")
  tap("ReaderNext")
  has("[Qq]ueue")
  snap("graph-later")
  tap("ReaderPrevious")
  fixtures:assert_queue_empty()
elseif env.stage == "constraint" then
  -- Given the earlier answer, when speech supplies a constraint, then the later answer stays on the same path.
  tap("ReaderSources")
  tap("ReaderContinue")
  voice(fixtures:upload("microphone",file("constraint.m4a")))
  gone("ReaderDelivery")
  snap("constraint-ack")
  tap("ReaderNext")
  has("[Qq]ueue")
  snap("kept-queue")
  tap("ReaderPrevious")
  tap("ReaderSources")
  snap("constraint-source")
  tap("ReaderCloseHistory")
  fixtures:assert_queue_empty()
elseif env.stage == "branch" then
  -- Given the revised earlier answer, when New question is chosen explicitly, then the pasted question gets a separate child thread.
  tap("ReaderToggle")
  tap("ReaderAdd")
  tap("ReaderMode-fork")
  snap("explicit-choice")
  capture("ReaderPaste",fixtures:upload("clipboard",{text="How much memory does breadth first search need?"}))
  gone("ReaderDelivery")
  snap("explicit-accepted")
  fixtures:assert_queue_empty()
elseif env.stage == "hint" then
  -- Given a selected answer, when Screenshot is tapped, then it only explains the desktop shortcut.
  tap("ReaderAdd")
  tap("ReaderMode-"..env.action)
  tap("ReaderScreenshot")
  has("desktop shortcut")
  snap("hint-"..env.action)
  tap("ReaderCaptureBack")
  gone("ReaderCapture")
  fixtures:assert_queue_empty()
elseif env.stage == "pages" then
  -- Given a desktop sender with two captures queued, when a new problem is opened, then the active selection changes and both new pages arrive in order.
  local pages=fixtures:upload("photos",{paths={file("page1.png"),file("page2.png")}})
  tap("ReaderAdd")
  tap("ReaderMode-new")
  capture("ReaderPick",pages)
  gone("ReaderDelivery")
  snap("pages-accepted")
  code()
  has("[Tt]wo [Ss]um",45000)
  snap("pages-solution")
  tap("ReaderSources")
  has("Photo 2")
  snap("pages-sources")
  fixtures:assert_queue_empty()
elseif env.stage == "paste" then
  -- Given a text constraint and an image of another constraint, when pasted in sequence, then Sources shows both on the new problem.
  local pasted=fixtures:queue("clipboard",{{text="Additional constraint: the array may contain duplicate numbers."},file("clipboard.png")})
  for i,occurrence in ipairs(pasted) do
    tap("ReaderContinue")
    capture("ReaderPaste",occurrence)
    gone("ReaderDelivery")
    snap("paste-sent-"..i)
    tap("ReaderSources")
    has(i == 1 and "duplicate numbers" or "Clipboard image")
    snap("clipboard-sources-"..i)
  end
  fixtures:assert_queue_empty()
else
  error("Unknown journey stage")
end
