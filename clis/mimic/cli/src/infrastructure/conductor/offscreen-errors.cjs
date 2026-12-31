module.exports = function exitOffscreenFixture(phase, detail, quit) {
  const path = process.env.WF_CONDUCTOR_OFFSCREEN_ERROR;
  if (!path) return false;
  const code = String(detail).match(/\b(?:ECONNREFUSED|ENOENT|ETIMEDOUT|EACCES)\b/)?.[0];
  try {
    require("node:fs").writeFileSync(path, code ? `${phase} (${code})` : phase);
  } finally {
    quit.exit(1);
  }
  return true;
};
