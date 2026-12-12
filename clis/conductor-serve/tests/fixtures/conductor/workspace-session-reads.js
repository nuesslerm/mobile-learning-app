(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke) return false;
  const invoke = bridge.invoke;
  bridge.invoke = function(command, args, options) {
    if (command === "plugin:sql|select" &&
        args.query.startsWith("SELECT * FROM sessions WHERE (workspace_id IN (?,?))") &&
        args.values.length === 2 && args.values[0] === args.values[1]) {
      args = {...args, query: args.query.replace("IN (?,?)", "IN (?)"), values: args.values.slice(0, 1)};
    }
    return invoke.call(this, command, args, options);
  };
  return true;
})()
