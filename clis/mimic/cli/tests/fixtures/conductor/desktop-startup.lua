-- Given a newly prepared Conductor fixture.
-- When the stock renderer and native server start.
-- Then the isolated profile shows the sign-in entry point.
device:assert_visible({text = "Sign up"}, {timeout = 20000})
