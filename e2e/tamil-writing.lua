--[[---
platform: browser
against: export
timeout: 180
units: part=vowels letters=1-2; part=vowels letters=3-4; part=vowels letters=5-6; part=consonant; part=write; part=words word=word-uyir-a; part=words word=word-uyir-aa; part=words word=word-uyir-i
focus: true
features: tamil-writing
---]]
local base = env.base or "http://127.0.0.1:8800/mla-tamagui"
local surface = {id="TamilWriteCanvasSurface"}
local part = env.part
local vowel_glyphs = {"அ", "ஆ", "இ", "ஈ", "உ", "ஊ"}

local function show_glyph(glyph)
  device:assert_visible({id="TamilWriteCanvasGuideGlyph", text=glyph}, {timeout=30000})
end

local function open(path, id)
  device:open_link(base .. path)
  device:assert_visible({id=id}, {timeout=30000})
end

local function finish(glyph)
  show_glyph(glyph)
  device:draw_strokes_on(surface, {source="template", human=true})
  device:assert_visible({id="TamilWriteHint", text="[1-9][0-9]* strokes?"})
  device:tap_on({id="TamilWriteDone"})
  device:assert_visible({id="TamilWriteVerdict", text="Practice complete"})
  local warnings = device:get_logs()
  assert_true(#warnings == 0, warnings[1] or "unexpected app warning")
end

local function next_letter(glyph)
  device:tap_on({text="Next character"})
  show_glyph(glyph)
end

if part == nil or part == "vowels" then
  local first, last = tostring(env.letters or "1-6"):match("^(%d+)-(%d+)$")
  first, last = assert(tonumber(first)), assert(tonumber(last))
  run_flow("Given an alphabet lesson, when the learner writes its vowels, then each full-size pad saves the selected letter", function()
    open("/tamil/alphabet", "TamilCourseScreen")
    device:tap_on({id="TamilLessonRow"})
    show_glyph(vowel_glyphs[1])
    for index = 2, first do next_letter(vowel_glyphs[index]) end
    for index = first, last do
      if index > first then next_letter(vowel_glyphs[index]) end
      finish(vowel_glyphs[index])
    end
  end)
end

if part == nil or part == "consonant" then
  run_flow("Given an existing lesson link, when the learner traces the first character, then the full-size pad shows completion", function()
    open("/tamil/uyirmei-k", "TamilWriteScreen")
    finish("க")
  end)
end

if part == nil or part == "write" then
  run_flow("Given the Handwriting library, when the learner writes a selected vowel, then the full-size pad shows completion", function()
    open("/tamil/handwriting", "TamilHandwritingCatalog")
    device:tap_on({id="TamilCharacter-uyir-a"})
    finish("அ")
  end)
end

if part == nil or part == "words" then
  local words = {["word-uyir-a"]="அம்மா", ["word-uyir-aa"]="ஆடு", ["word-uyir-i"]="இலை"}
  local function write_word(id)
    local glyph = assert(words[id], "unknown word: " .. id)
    run_flow("Given the word " .. glyph .. ", when traced on the full-size pad, then it shows completion", function()
      open("/tamil/write/" .. id, "TamilWriteScreen")
      finish(glyph)
    end)
  end
  if env.word then write_word(env.word)
  else
    for _, id in ipairs({"word-uyir-a", "word-uyir-aa", "word-uyir-i"}) do write_word(id) end
  end
end
