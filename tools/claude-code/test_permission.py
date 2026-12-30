"""Tries out permission.ps1 with made-up requests and a stand-in for Reshell. Nothing is shown: python tools/claude-code/test_permission.py"""
import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HOOK = Path(__file__).with_name("permission.ps1")
# Writes down the question, then says the next of the words. "-" is nobody answering, "~" is somebody taking their time.
STAND_IN = """import sys, time, pathlib
here = pathlib.Path(__file__).parent
n = len(list(here.glob("question*")))
(here / f"question{n}").write_bytes(sys.stdin.buffer.read())
word = (here / "words").read_text("utf-8").split("|")[n]
if word == "~": time.sleep(20)
if word in "-~": sys.exit(1)
sys.stdout.buffer.write(word.encode())
"""


def hook(words, tool="Bash", inputs=None, cwd="E:\\Boats", there=True, raw=None, call=None, later=None, **more):
    """What the hook prints, the questions that were asked, and how long it took. For the end of a turn: what Claude hears."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        d = Path(folder)
        (d / "words").write_text(words, "utf-8")
        (d / "stand_in.py").write_text(STAND_IN, "utf-8")
        (d / "reshell.cmd").write_text(f'@"{sys.executable}" "%~dp0stand_in.py"\n')
        request = {"cwd": cwd, "tool_name": tool, "tool_input": inputs or {"command": "ls"}, **more}
        if later:
            request["transcript_path"] = str(d / "said.jsonl")
            (d / "said.jsonl").write_text(HUMAN + "\n", "utf-8")
        if call:
            request["transcript_path"] = str(d / "said.jsonl")
            use = {"type": "tool_use", "id": "call_1", "name": tool, "input": request["tool_input"]}
            (d / "said.jsonl").write_text(json.dumps({"message": {"content": [use]}}, separators=(",", ":")) + "\n", "utf-8")
        data = raw if raw is not None else json.dumps(request, ensure_ascii=False).encode()
        command = ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", HOOK]
        command += ["-Reshell", d / ("reshell.cmd" if there else "none.exe")]
        env = {k: v for k, v in os.environ.items() if k != "CLAUDE_PROJECT_DIR"}
        start = time.monotonic()
        # Files, because a pipe would also wait for the program behind the stand-in.
        with open(d / "out", "wb") as o, open(d / "err", "wb") as e:
            p = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=o, stderr=e, env=env)
        p.stdin.write(data)
        p.stdin.close()
        if call or later:
            while not (d / "question0").exists() and time.monotonic() - start < 15:
                time.sleep(0.1)
            time.sleep(1.5)
            with open(d / "said.jsonl", "a", encoding="utf-8") as f:
                f.write((later or '{"message":{"content":[{"tool_use_id":"' + call + '","type":"tool_result"}]}}') + "\n")
        code = p.wait()
        took = time.monotonic() - start
        out = (d / "out").read_text("utf-8")
        if "-v" in sys.argv:
            print((d / "err").read_text("utf-8", "replace"))
        asked = [json.loads(q.read_bytes()) for q in sorted(d.glob("question*"))]
        if more.get("hook_event_name") == "PostToolUse":
            assert (code, out) in [(0, ""), (2, "")], (code, out)
            return (d / "err").read_text("utf-8") if code else None, asked, took
        assert code == 0
        decision = json.loads(out)["hookSpecificOutput"]["decision"] if out else None
        return decision, asked, took


def choice(question, *labels, **more):
    options = [{"label": n, "description": f"About {n}"} for n in labels]
    return {"question": question, "header": "H", "options": options, "multiSelect": False, **more}


def turn(words, response="Shown in the next-step box.", later=None, **inputs):
    """The question with buttons that the desktop app shows at the end of a turn."""
    return dict(words=words, tool="mcp__ccd_turn__wrap_up", inputs={"recap": "The boat floats.", **inputs}, later=later,
                hook_event_name="PostToolUse", tool_use_id="call_1", tool_response=[{"type": "text", "text": response}])


HUMAN = '{"type":"user","origin":{"kind":"human"},"message":{"content":"Go on"}}'
NEWER = '{"message":{"content":[{"type":"tool_use","id":"call_%d","name":"mcp__ccd_turn__wrap_up"}]}}'
TWO_WAYS = [{"label": "Paint it", "line": "In blué."}, {"label": "Not now"}]
STEPS = [{"text": "Buy rope"}, {"text": "Tie it"}, {"text": "Sail", "asks_first": True}]
ONE = {"questions": [choice("Which rope?", "Hemp", "Nylon é")]}
TWO = {"questions": [choice("Which rope?", "Hemp", "Nylon"), choice("How long?", "5 m", "9 m")]}
PLAN = {"plan": "# Boats\n1. Buy <rope>", "planFilePath": "C:\\p.md", "list": ["one"]}
CASES = {
    "allow": dict(words="Allow", inputs={"command": "git log\n\tcat 'é'", "description": "Look", "run_in_background": True}),
    "deny": dict(words="Deny"),
    "nobody": dict(words="-"),
    "other_word": dict(words="allow"),
    "no_reshell": dict(words="Allow", there=False),
    "not_json": dict(words="Allow", raw=b"nonsense"),
    "nothing": dict(words="Allow", raw=b""),
    "long": dict(words="Deny", inputs={"command": "echo " + "a" * 2000}),
    "long_allow": dict(words="Allow", inputs={"command": "echo " + "\U0001f600" * 2000}),
    "lines": dict(words="Deny", inputs={"command": "row 123\n" * 200}),
    "tree": dict(words="Allow", tool="mcp__boats__sail", inputs={"to": {"x": [1]}, "note": "a\nb"},
                 cwd="E:\\Boats\\.claude\\worktrees\\new-sail"),
    "long_folder": dict(words="-", cwd="E:\\" + "b" * 90),
    "plan": dict(words="Allow", tool="ExitPlanMode", inputs=PLAN),
    "one": dict(words="Nylon é", tool="AskUserQuestion", inputs=ONE),
    "two": dict(words="Hemp|9 m", tool="AskUserQuestion", inputs=TWO),
    "half": dict(words="Hemp|-", tool="AskUserQuestion", inputs=TWO),
    "several": dict(words="a", tool="AskUserQuestion", inputs={"questions": [choice("Which?", "a", "b", multiSelect=True)]}),
    "six": dict(words="a", tool="AskUserQuestion", inputs={"questions": [choice("Which?", *"abcdef")]}),
    "turn": turn("Paint it", ask="What next?", actions=TWO_WAYS),
    "turn_nobody": turn("-", ask="What next?", actions=TWO_WAYS),
    "turn_nothing": turn("a"),
    "turn_refused": turn("Paint it", "Not shown: no", ask="What next?", actions=TWO_WAYS),
    "turn_app": turn("Commit", ask="Commit it?", actions=[{"action": "commit"}, {"action": "archive"}]),
    "turn_archive": turn("a", ask="Archive it?", actions=[{"action": "archive", "label": "Archive"}]),
    "turn_steps": turn("Next 2 steps", ask="Go on?", steps=STEPS),
    "turn_long": turn("Not now", ask="What next?", actions=TWO_WAYS, recap="a" * 1000),
    "turn_answered": turn("~", ask="What next?", actions=TWO_WAYS, later=HUMAN),
    "turn_newer": turn("~", ask="What next?", actions=TWO_WAYS, later=NEWER % 2),
    "turn_own": turn("Paint it", ask="What next?", actions=TWO_WAYS, later=NEWER % 1),
    "answered_there": dict(words="~", call="call_1"),
    "answered_other": dict(words="Allow", call="call_2"),
}


class Hook(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with ThreadPoolExecutor(6) as pool:
            cls.got = dict(zip(CASES, pool.map(lambda c: hook(**c), CASES.values())))

    def test_a_press_decides(self):
        decision, [q], _ = self.got["allow"]
        self.assertEqual(decision, {"behavior": "allow"})
        self.assertEqual((q["app"], q["title"], q["buttons"]), ("Claude in Boats", "Run this command?", ["Allow", "Deny"]))
        self.assertEqual(q["text"], "git log\n    cat 'é'\ndescription: Look\nrun_in_background: true")
        self.assertEqual(self.got["deny"][0]["behavior"], "deny")

    def test_without_an_answer_claude_asks(self):
        for name in ["nobody", "other_word", "no_reshell", "not_json", "nothing"]:
            self.assertIsNone(self.got[name][0], name)

    def test_what_does_not_fit_cannot_be_allowed(self):
        decision, [q], _ = self.got["long"]
        self.assertEqual((decision["behavior"], q["buttons"]), ("deny", ["Deny"]))
        self.assertLessEqual(len(q["text"]), 1000)
        self.assertIn("only the start of 2005 characters", q["text"])
        self.assertEqual(self.got["long_allow"][1][0]["buttons"], ["Deny"])
        q = self.got["lines"][1][0]
        self.assertEqual((q["buttons"], q["text"].count("row"), len(q["text"].splitlines())), (["Deny"], 10, 13))

    def test_any_tool_is_shown_with_all_its_inputs(self):
        decision, [q], _ = self.got["tree"]
        self.assertEqual((decision, q["app"], q["title"]), ({"behavior": "allow"}, "Claude in Boats", "Use mcp__boats__sail?"))
        self.assertEqual(q["text"], 'to: {"x":[1]}\nnote:\na\nb')
        self.assertEqual(self.got["long_folder"][1][0]["app"], "Claude")

    def test_a_plan_goes_back_as_it_was(self):
        self.assertEqual(self.got["plan"][0], {"behavior": "allow", "updatedInput": PLAN})

    def test_choices_are_buttons(self):
        decision, [q], _ = self.got["one"]
        self.assertEqual(decision["updatedInput"], {**ONE, "answers": {"Which rope?": "Nylon é"}})
        self.assertEqual((q["title"], q["buttons"]), ("Which rope?", ["Hemp", "Nylon é"]))
        self.assertEqual(q["text"], "Hemp: About Hemp\nNylon é: About Nylon é")
        self.assertEqual(self.got["two"][0]["updatedInput"]["answers"], {"Which rope?": "Hemp", "How long?": "9 m"})
        self.assertIn("Question 2 of 2", self.got["two"][1][1]["text"])
        self.assertIsNone(self.got["half"][0])
        for name in ["several", "six"]:
            self.assertEqual(self.got[name][:2], (None, []), name)

    def test_the_question_goes_when_claude_has_the_answer(self):
        decision, asked, took = self.got["answered_there"]
        self.assertEqual((decision, len(asked)), (None, 1))
        self.assertLess(took, 15)
        self.assertEqual(self.got["answered_other"][0], {"behavior": "allow"})

    def test_the_choices_at_the_end_of_a_turn(self):
        said, [q], _ = self.got["turn"]
        self.assertIn('"What next?" with a press on "Paint it"', said)
        self.assertTrue(said.endswith("\nIn blué."), said)
        self.assertEqual((q["app"], q["title"], q["buttons"]), ("Claude in Boats", "What next?", ["Paint it", "Not now"]))
        self.assertEqual(q["text"], "The boat floats.\nPaint it: In blué.")
        self.assertEqual(self.got["turn_long"][1][0]["text"], "Paint it: In blué.")
        self.assertIsNone(self.got["turn_nobody"][0])
        for name in ["turn_nothing", "turn_refused", "turn_archive"]:
            self.assertEqual(self.got[name][:2], (None, []), name)

    def test_buttons_of_the_app_and_steps_of_a_plan(self):
        said, [q], _ = self.got["turn_app"]
        self.assertEqual(q["buttons"], ["Commit"])
        self.assertIn('press on "Commit"', said)
        said, [q], _ = self.got["turn_steps"]
        self.assertEqual((q["buttons"], q["text"]), (["Next step", "Next 2 steps"], "The boat floats.\nBuy rope\nTie it"))
        self.assertTrue(said.endswith("\nBuy rope\nTie it"), said)

    def test_the_choices_go_when_the_turn_is_over(self):
        for name in ["turn_answered", "turn_newer"]:
            said, asked, took = self.got[name]
            self.assertEqual((said, len(asked)), (None, 1), name)
            self.assertLess(took, 15, name)
        self.assertIsNotNone(self.got["turn_own"][0])


if __name__ == "__main__":
    unittest.main()
