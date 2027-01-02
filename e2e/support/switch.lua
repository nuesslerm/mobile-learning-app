-- A web switch is a box around the real input, which takes the tap; natively the testID is the switch itself.
return function(device, id)
  if device.platform == "browser" then return {css = ('[data-testid="%s"] input[role="switch"]'):format(id)} end
  return {id = id}
end
