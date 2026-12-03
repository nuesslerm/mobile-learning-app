"""Explore an isolated Codex composer with fixture-owned inputs."""
import json
import time


EDITOR = "[data-testid='composer-input'] [contenteditable='true']"
SEND = "[data-testid='composer-send-button']"
WORKSPACE = "a[data-testid='left-sidebar-workspace-item']"
PROJECT = "[data-wf-composer-project]"
STOP = "button:has(svg[class~='size-2.5'][class~='fill-current'])"
PROMPT = "Start held turn."
VIEW = """(() => {
    const editor = document.querySelector(%s);
    const visible = el => el.checkVisibility() && el.getBoundingClientRect().width > 0;
    const visibleControl = selector => [...document.querySelectorAll(selector)].some(visible);
    const mounted = !!editor && visible(editor);
    const canTapEditor = mounted && (() => {
        const {left, top, width, height} = editor.getBoundingClientRect();
        return editor.contains(document.elementFromPoint(left + width / 2, top + height / 2));
    })();
    const project = [...document.querySelectorAll("span, button")].find(el =>
        el.textContent.trim() === "conductor-fixture" && visible(el));
    if (project) project.setAttribute("data-wf-composer-project", "");
    return {
        project: !!project,
        workspace: visibleControl(%s),
        mounted,
        ready: canTapEditor,
        draft: editor?.textContent ? editor.innerText : "",
        slash: document.body.innerText.includes("Set the objective Codex should keep working toward"),
        partial: document.body.innerText.includes("Fixture partial response."),
        stoppable: visibleControl(%s),
        canSend: visibleControl(%s + ":not(:disabled)")
    };
})()""" % tuple(map(json.dumps, (EDITOR, WORKSPACE, STOP, SEND)))


def verify_inputs(trace, expected):
    def signature(event):
        kind = event["kind"]
        return kind, event[{"tap": "ref", "press": "key", "type": "chars"}[kind]]

    recorded = [json.loads(line) for line in trace.read_text().splitlines()]
    if [signature(event) for event in recorded] != [signature(event) for event in expected]:
        raise ValueError("Composer input trace disagrees with the planner report")
    return len(recorded)


def verify_turn(log):
    turns = [json.loads(line) for line in log.read_text().splitlines()]
    if [row["method"] for row in turns] != ["turn/start", "turn/interrupt"]:
        raise ValueError("Expected exactly one provider turn and one interrupt")
    started, interrupted = turns
    if started["prompt"] != PROMPT or (started["thread"], started["turn"]) != (
        interrupted["thread"], interrupted["turn"]
    ):
        raise ValueError("The provider prompt or interrupted turn changed")
    return {"turns": 1, "interrupts": 1}


def explore(call, choose, report):
    def view():
        return json.loads(call("eval", expression=VIEW)["result"])

    def wait_for(predicate, description):
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            state = view()
            if predicate(state):
                return state
            time.sleep(0.25)
        raise ValueError(f"Composer did not reach {description}")

    def input_event(method, **params):
        call(method, **params)
        field = {"tap": "ref", "press": "key", "type": "text"}[method]
        event = {"kind": method}
        if method == "type":
            event["chars"] = len(params[field])
        else:
            event[field] = params[field]
        report.setdefault("composerInputs", []).append(event)

    def type_text(text):
        input_event("type", ref=EDITOR, text=text, atCaret=True)

    def key(name):
        input_event("press", key=name)

    initial = view()
    if not initial["mounted"]:
        if not initial["workspace"]:
            wait_for(lambda state: state["project"], "the synthetic project control")
            input_event("tap", ref=PROJECT)
        wait_for(lambda state: state["workspace"], "the seeded workspace link")
        input_event("tap", ref=WORKSPACE)
    wait_for(lambda state: state["ready"] and not state["draft"], "an empty composer")
    input_event("tap", ref=EDITOR)

    def draft_lines(state):
        return [line.strip() for line in state["draft"].splitlines() if line.strip()]

    def multiline():
        type_text("Fixture draft.")
        key("Shift+Enter")
        type_text("Second line.")
        wait_for(lambda state: draft_lines(state) == ["Fixture draft.", "Second line."],
                 "the two-line draft")
        key("Backspace")
        wait_for(lambda state: draft_lines(state) == ["Fixture draft.", "Second line"],
                 "the edited draft")
        key("Meta+a")
        key("Backspace")
        wait_for(lambda state: not state["draft"], "the cleared draft")

    def slash():
        type_text("/goal")
        wait_for(lambda state: state["slash"], "the Goal command picker")
        key("Escape")
        wait_for(lambda state: not state["slash"], "the dismissed command picker")
        key("Meta+a")
        key("Backspace")
        wait_for(lambda state: not state["draft"], "the cleared command draft")

    scenarios = {"draft": multiline, "slash": slash}
    first = choose({"draft": "Edit a two-line draft", "slash": "Filter and dismiss the Goal slash picker"})
    for name in (first, next(name for name in scenarios if name != first)):
        report["actions"].append({"composerScenario": name})
        scenarios[name]()

    type_text(PROMPT)
    wait_for(lambda state: state["draft"].strip() == PROMPT and state["canSend"], "the fixture prompt ready to send")
    send = choose({"button": "Click the composer Send button", "enter": "Press Enter to send the prompt"})
    report["actions"].append({"composerSend": send})
    if send == "button":
        input_event("tap", ref=SEND)
    else:
        key("Enter")
    wait_for(lambda state: state["partial"] and state["stoppable"], "a held partial reply")
    input_event("tap", ref=STOP)
    wait_for(lambda state: state["partial"] and not state["stoppable"], "the stopped turn")
    report["agentFinished"] = True
