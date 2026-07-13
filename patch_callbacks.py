import re

with open("src/main.rs", "r") as f:
    content = f.read()

# Replace `let mut raw_lines = raw_lines.clone();` and `let mut update_all_lines = update_all_lines.clone();` inside ui.on_*
content = content.replace("let mut raw_lines = raw_lines.clone();", "let raw_lines_rc = raw_lines_rc.clone();\n        let mut commit_history = commit_history.clone();")
content = content.replace("let mut raw_lines_rc = raw_lines_rc.clone();", "let raw_lines_rc = raw_lines_rc.clone();")

# We need to replace `raw_lines[idx] = ` with `raw_lines_rc.borrow_mut()[idx] = `
# Actually it's easier to do this block by block. Let's find `ui.on_line_edited`.
# We'll just replace `raw_lines` with `lines` and add `commit_history(); let mut lines = raw_lines_rc.borrow_mut();` inside the move closures.
def patch_closure(name):
    global content
    pattern = r'(ui\.on_' + name + r'\(\{.*?move \|.*?\| \{)'
    match = re.search(pattern, content, flags=re.DOTALL)
    if match:
        start_idx = match.end()
        # insert `commit_history(); let mut raw_lines = raw_lines_rc.borrow_mut();`
        injection = "\n            commit_history();\n            let mut raw_lines = raw_lines_rc.borrow_mut();"
        content = content[:start_idx] + injection + content[start_idx:]

for name in ["line_edited", "split_line", "merge_line", "insert_tab", "table_cell_edited", "table_title_edited", "table_delete_requested", "table_row_added", "table_col_added"]:
    patch_closure(name)

with open("src/main.rs", "w") as f:
    f.write(content)

