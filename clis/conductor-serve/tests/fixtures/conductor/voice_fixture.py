"""Synthetic speech callbacks for the desktop composer."""

from contextlib import closing
import json
import sqlite3

TRANSCRIPT = "Fixture dictation."
REPLY = "Fixture received the dictated text."


def configure(database, agent):
    with closing(sqlite3.connect(database)) as db, db:
        db.execute(
            "INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) "
            "VALUES ('voice_mode','true',datetime('now'),datetime('now'),datetime('now'))"
        )
    (agent / "voice.json").write_text(json.dumps({"transcript": TRANSCRIPT, "reply": REPLY}))


def prepare(source):
    bridge = r"""
(() => {
  const desktop = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!desktop?.invoke || !document.body) return false;
  const invoke = desktop.invoke;
  let active;
  let attempt = 0;
  const progress = (state) => { document.body.dataset.wfVoiceStep = state; };
  desktop.invoke = async function(command, args, options) {
    if (command === "on_device_speech_available") return true;
    if (command === "start_on_device_speech") {
      if (active || !args.onEvent || attempt >= 3) throw new Error("Unexpected speech start");
      const channel = args.onEvent;
      active = {session: args.session, send: event => channel.onmessage(event)};
      attempt++;
      if (attempt === 1) {
        const {send} = active;
        active = undefined;
        queueMicrotask(() => { send({type: "microphoneDenied"}); progress("denied"); });
      } else if (attempt === 2) {
        progress("connecting");
      } else {
        const {send} = active;
        queueMicrotask(() => {
          send({type: "recording"});
          send({type: "transcript", text: __TRANSCRIPT__});
          progress("recording");
        });
      }
      return;
    }
    if (command === "cancel_on_device_speech" || command === "stop_on_device_speech") {
      if (active?.session !== args.session) throw new Error("Speech ended in a different session");
      const {send} = active;
      active = undefined;
      if (command === "cancel_on_device_speech" && attempt === 2) {
        queueMicrotask(() => { send({type: "transcript", text: "Ignored late text."}); progress("cancelled"); });
      } else if (command === "stop_on_device_speech" && attempt === 3) {
        queueMicrotask(() => { send({type: "finished", transcript: __TRANSCRIPT__}); progress("finished"); });
      } else {
        throw new Error("Unexpected speech completion");
      }
      return;
    }
    return invoke.call(this, command, args, options);
  };
  return true;
})()
"""
    return f"({source}) && ({bridge.replace('__TRANSCRIPT__', json.dumps(TRANSCRIPT))})"


def verify_capture(cassette):
    queries = []
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        for step in json.loads(line).get("steps", []):
            value = step.get("payload")
            if step["dir"] != "c2s" or not isinstance(value, dict):
                continue
            if value.get("cmd", "").endswith("_on_device_speech"):
                raise ValueError("A synthetic speech call reached the real native server")
            if value.get("cmd") == "rpc_to_sidecar":
                envelope = json.loads(value["args"]["line"])
                if envelope.get("method") == "query":
                    queries.append(envelope["params"])
    query, = queries
    if query["message"] != TRANSCRIPT or query["prompt"] != TRANSCRIPT:
        raise ValueError("The provider query did not send the exact dictated text")
    return {"recordedTurns": 1}


def verify_shortcut(receipt):
    action = json.loads(receipt.read_text())
    if action != {"step": "voice-shortcut", "key": "Control+Shift+D"}:
        raise ValueError("The denied attempt did not start with the voice shortcut")
    return {"shortcut": action["key"]}


def verify_turn(agent):
    if (agent / "voice-turn.log").read_text() != TRANSCRIPT:
        raise ValueError("The provider did not receive the dictated text")
    if (agent / "turns.log").read_text().splitlines() != ["turn/start"]:
        raise ValueError("The fixture must dispatch only the explicit send")
    return {"providerTurns": 1}
