-- Given a settled answer, when reading down, then capture every screen through the last line.
return function(prefix, take)
 local function tap(id) device:tap_on({id=id}) end
 local function see(id,ms) device:extended_wait_until{visible={id=id},timeout=ms} end
 local function page(id,tail,name,x)
  local pane=assert(device:get_element({id=id})).bounds
  for i=0,10 do
   local last=device:get_element({id=tail})
   -- The harness clips bounds to the viewport. Only the gap below the final row proves it fits.
   if last and last.bounds.bottom<pane.bottom-1 then return i end
   assert(i<10,"Could not reach "..tail)
   device:swipe(x..",65%",x..",24%",{duration=850,label="Read "..name})
   take("review-"..prefix..name.."-"..(i+1))
  end
 end
 if not device:get_element({id="ReaderExplanation"}) then return end
 page("ReaderExplanation","ReaderWalkthrough","explanation","63%")
 do
  local pane=device:get_element({id="ReaderExplanation"}).bounds
  for i=0,10 do
   local first=device:get_element({id="ReaderQuestion"})
   if first and first.bounds.top>pane.top+1 then break end
   assert(i<10,"Could not return to the start of the explanation")
   device:swipe("63%,31%","63%,73%",{duration=850,label="Return to the question"})
  end
  take("review-"..prefix.."return")
 end
 if device:get_element({id="ReaderExpandExplanation"}) then
  tap("ReaderExpandExplanation")
  see("ReaderFullExplanation",5000)
  take("review-"..prefix.."fullscreen")
  page("ReaderFullBody","ReaderFullEnd","full","27%")
  tap("ReaderCloseExplanation")
  see("ReaderExplanation",5000)
 end
 if device:get_element({id="ReaderEquation"}) then
  tap("ReaderEquation")
  see("ReaderFormulaDetail",5000)
  take("review-"..prefix.."formula")
  page("ReaderFormulaBody","ReaderFormulaTerms","symbols","27%")
  tap("ReaderCloseFormula")
  see("ReaderEquation",5000)
  take("review-"..prefix.."closed")
 end
end
