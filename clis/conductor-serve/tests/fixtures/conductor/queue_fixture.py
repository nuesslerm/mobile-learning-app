"""Expected provider delivery for the stock and RCA-backed desktop queue journey."""
import json


QUEUE_SETTINGS = {
    "default_message_send_mode": "queued",
    "feature_flag_override:queue-messages-disabled": "false",
}


def verify_queue_delivery(log):
    turns = [json.loads(line) for line in log.read_text().splitlines()]
    if [row["method"] for row in turns] != ["turn/start", "turn/interrupt", "turn/start"]:
        raise RuntimeError("Expected one interrupt and one queued dispatch")
    held, stopped, resumed = turns
    if (held["thread"] != stopped["thread"] or stopped["thread"] != resumed["thread"]
            or held["turn"] != stopped["turn"] or held["turn"] == resumed["turn"]
            or held["prompt"] != "Start held turn." or resumed["prompt"] != "Resume this queued message."):
        raise RuntimeError("Queue delivery changed the prompt, turn, or thread identity")
