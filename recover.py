import json

log_path = "/home/toptimus47/.gemini/antigravity-ide/brain/7495d8a8-14a1-4781-89e0-fd66d887226f/.system_generated/logs/transcript.jsonl"
last_content = None

with open(log_path, 'r') as f:
    for line in f:
        try:
            data = json.loads(line)
            content = data.get("content", "")
            if "fn check_lints" in content and "fn determine_active_spans" in content:
                last_content = content
            elif "let mut undo_stack =" in content:
                last_content = content
        except Exception as e:
            pass

print("Found something!" if last_content else "Not found.")
