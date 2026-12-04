"""Scripted request and answer handling for a disposable Codex turn."""
from time import time

APPROVAL = "item/commandExecution/requestApproval"
QUESTION = "item/tool/requestUserInput"
CASES = (
    ("Approve the synthetic command.", APPROVAL, "accept", "Fixture approval accepted."),
    ("Deny the synthetic command.", APPROVAL, "decline", "Fixture approval declined."),
    ("Ask a synthetic question.", QUESTION, "Fixture choice B", "Fixture answer recorded."),
)


class DecisionServer:
    def __init__(self, respond, record, finish, stream_reply):
        self.respond = respond
        self.record = record
        self.finish = finish
        self.stream_reply = stream_reply
        self.pending = {}
        self.next_id = 100000

    def expects(self, prompt):
        return any(case[0] == prompt for case in CASES)

    def request(self, prompt, thread, turn, cwd, environment):
        case = next((case for case in CASES if case[0] == prompt), None)
        if case is None:
            return False
        _, method, decision, reply = case
        request = self.next_id
        self.next_id += 1
        self.pending[request] = (thread, turn, method, decision, reply)
        params = {"threadId": thread, "turnId": turn, "itemId": f"fixture-decision-{request}"}
        if method == APPROVAL:
            params.update(command="printf fixture", cwd=cwd, startedAtMs=int(time() * 1000),
                          reason="Confirm execution in the disposable fixture.",
                          environmentId=environment)
        else:
            params.update(isBlocking=True, autoResolutionMs=120000)
            params["questions"] = [{
                "id": "fixture-action", "header": "Fixture selection",
                "question": "Which option should the fixture use?",
                "isOther": False, "isSecret": False,
                "options": [
                    {"label": "Fixture choice A", "description": "First test option"},
                    {"label": "Fixture choice B", "description": "Second test option"},
                ],
            }]
        self.record("turn/start", thread=thread, turn=turn, prompt=prompt, request=request)
        self.respond(id=request, method=method, params=params)
        return True

    def reply(self, envelope):
        request = envelope["id"]
        thread, turn, method, expected, reply = self.pending.pop(request)
        if envelope.get("error"):
            raise ValueError(f"{method} was rejected: {envelope['error']}")
        result = envelope.get("result") or {}
        if method == APPROVAL:
            answer = result.get("decision")
        else:
            answers = result.get("answers", {}).get("fixture-action", {}).get("answers")
            answer = answers[0] if isinstance(answers, list) and len(answers) == 1 else None
        if answer != expected:
            raise ValueError(f"{method} returned {answer!r}, expected {expected!r}")
        self.record("decision", request=request, thread=thread, turn=turn, answer=answer)
        self.finish(turn, "completed", self.stream_reply(turn, reply))
