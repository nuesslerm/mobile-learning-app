(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  const invoke = bridge.invoke;
  bridge.invoke = async function (command, args, rest) {
    if (command === "plugin:clipboard-manager|write_text") {
      if (args.text !== "# Verify fixture plan\n\n1. Inspect input.\n2. Verify output.") {
        throw new Error("Unexpected copied fixture plan");
      }
      document.body.dataset.wfPlanCopied = "true";
      return null;
    }
    return invoke.call(this, command, args, rest);
  };
  return true;
})()
