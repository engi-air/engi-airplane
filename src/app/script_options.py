"""Extract common CLI declarations from source without importing target scripts."""
import ast
import json
import os
import re
import shlex
import sys


MAX_SOURCE = 64 * 1024


def literal(node, default=None):
    try:
        value = ast.literal_eval(node)
        return value if isinstance(value, (str, int, float, bool, list, tuple, type(None))) else default
    except (ValueError, TypeError, SyntaxError):
        return default


def text(value):
    if value is None:
        return None
    if isinstance(value, bool):
        return str(value).lower()
    return str(value)[:500]


def option(flags, name=None, takes_value=False, **values):
    return dict(id="", flags=flags, name=name or (flags[0] if flags else "argument"),
                takesValue=takes_value, minValues=1 if takes_value else 0,
                maxValues=1 if takes_value else 0, required=False, choices=[],
                defaultValue=None, help=None, command=[], exclusive=None, valueType="text", **values)


def finish(options, commands, required=False, required_groups=None, has_arguments=False):
    for index, value in enumerate(options):
        value["id"] = str(index)
    return {"options": options[:64], "commands": commands[:32], "commandRequired": required,
            "requiredGroups": required_groups or [], "hasArguments": bool(options or commands or has_arguments)}


def python_options(source):
    try:
        tree = ast.parse(source)
    except (SyntaxError, ValueError, RecursionError):
        return finish([], [])
    parents = {}
    for parent in ast.walk(tree):
        for child in ast.iter_child_nodes(parent):
            parents[child] = parent
    calls = sorted((node for node in ast.walk(tree) if isinstance(node, ast.Call)),
                   key=lambda node: (node.lineno, node.col_offset))
    scopes, subparsers, groups = {}, {}, {}
    options, commands, required, required_groups = [], [], False, []
    for call in calls:
        if not isinstance(call.func, ast.Attribute):
            continue
        method = call.func.attr
        receiver = call.func.value.id if isinstance(call.func.value, ast.Name) else None
        keywords = {value.arg: value.value for value in call.keywords if value.arg}
        parent = parents.get(call)
        target = None
        if isinstance(parent, (ast.Assign, ast.AnnAssign)):
            targets = parent.targets if isinstance(parent, ast.Assign) else [parent.target]
            if targets and isinstance(targets[0], ast.Name):
                target = targets[0].id
        scope = scopes.get(receiver, [])
        if method == "ArgumentParser" and target:
            scopes[target] = []
        elif method == "add_subparsers" and target:
            subparsers[target] = scope
            if not scope:
                required = literal(keywords.get("required"), False) is True
        elif method == "add_parser" and receiver in subparsers and call.args:
            name = literal(call.args[0])
            if isinstance(name, str):
                command = subparsers[receiver] + [name]
                commands.append({"path": command, "help": text(literal(keywords.get("help")))})
                if target:
                    scopes[target] = command
        elif method in ("add_argument_group", "add_mutually_exclusive_group") and target:
            scopes[target] = scope
            if method == "add_mutually_exclusive_group":
                groups[target] = "/".join(scope + [target])
                if literal(keywords.get("required"), False) is True:
                    required_groups.append({"id": groups[target], "command": scope})
        elif method == "add_argument" and call.args:
            names = [literal(value) for value in call.args]
            if not names or not all(isinstance(name, str) for name in names):
                continue
            flags = [name for name in names if name.startswith("-")]
            positional = not flags
            action_node = keywords.get("action")
            action = literal(action_node)
            if isinstance(action_node, ast.Attribute):
                action = action_node.attr
            boolean = action in ("store_true", "store_false", "store_const", "append_const", "count", "help", "version", "BooleanOptionalAction")
            nargs = literal(keywords.get("nargs"), 1)
            if isinstance(keywords.get("nargs"), ast.Attribute) and keywords["nargs"].attr == "REMAINDER":
                nargs = "*"
            takes_value = not boolean
            minimum = 0 if boolean or nargs in ("?", "*") else nargs if isinstance(nargs, int) else 1
            maximum = 0 if boolean else nargs if isinstance(nargs, int) else 1 if nargs == "?" else None
            default = literal(keywords.get("default"))
            if isinstance(default, (list, tuple)):
                default = shlex.join(str(value) for value in default)
            value = option(flags, name=names[0], takes_value=takes_value)
            value.update(command=scope, required=literal(keywords.get("required"), False) is True or (positional and minimum > 0),
                         minValues=minimum, maxValues=maximum, defaultValue=text(default),
                         help=text(literal(keywords.get("help"))), exclusive=groups.get(receiver))
            choices = literal(keywords.get("choices"), [])
            if isinstance(choices, (list, tuple)):
                value["choices"] = [text(choice) for choice in choices[:64]]
            value_type = keywords.get("type")
            if isinstance(value_type, ast.Name) and value_type.id in ("int", "float"):
                value["valueType"] = value_type.id
            if action in ("append", "extend") or (not boolean and nargs in ("*", "+")):
                value["maxValues"] = None
                value["repeat"] = action == "append"
            if action == "BooleanOptionalAction":
                long = next((flag for flag in flags if flag.startswith("--")), None)
                if long:
                    value["negativeFlag"] = "--no-" + long[2:]
            options.append(value)
    # Only leaf subcommands need selection; their full path also selects parents.
    leaves = [command for command in commands if not any(
        len(other["path"]) > len(command["path"]) and other["path"][:len(command["path"])] == command["path"]
        for other in commands)]
    has_arguments = any(isinstance(node, ast.Attribute) and node.attr == "argv" for node in ast.walk(tree)) or any(
        isinstance(call.func, ast.Attribute) and call.func.attr in ("ArgumentParser", "add_argument", "parse_args", "parse_known_args", "option", "argument", "command", "group", "Option", "Argument", "Typer") for call in calls)
    return finish(options, leaves, required, required_groups, has_arguments)


def shell_option_ids(schema):
    # Form state must follow the flag, not its position in a changing source file.
    for value in schema["options"]:
        canonical = next((flag for flag in value["flags"] if flag.startswith("--")), value["flags"][0])
        value["id"] = "flag:" + canonical
    return schema


def shell_options(source):
    options, commands = [], []
    def add(flags, takes_value=False, description=None, **extra):
        flags = list(dict.fromkeys(flags))
        if not flags:
            return
        existing = next((value for value in options if set(value["flags"]) & set(flags)), None)
        if existing:
            existing["flags"] = list(dict.fromkeys(existing["flags"] + flags))
            existing["takesValue"] |= takes_value
            existing["minValues"] = existing["maxValues"] = int(existing["takesValue"])
            if description:
                existing["help"] = description
            return
        value = option(flags, takes_value=takes_value)
        value.update(help=description, **extra)
        options.append(value)
    code = '\n'.join(line for line in source.splitlines() if not line.lstrip().startswith('#'))
    getopts = re.search(r'\bgetopts\s+(?:([\'"])(.*?)\1|([:a-zA-Z0-9]+))', code)
    if getopts:
        spec = (getopts.group(2) or getopts.group(3)).lstrip(":")
        for index, character in enumerate(spec):
            if character.isalnum():
                add(["-" + character], index + 1 < len(spec) and spec[index + 1] == ":")
    cases = []
    lines = source.splitlines()
    for index, original in enumerate(lines):
        line = original.strip()
        if line.startswith("case "):
            cases.append(bool(re.search(r'\$(?:\{?1\b|\{?(?:arg|option|opt|command|cmd)\b)', line)))
            continue
        if line.startswith("esac"):
            if cases:
                cases.pop()
            continue
        if cases and cases[-1] and ")" in line and not line.startswith("#"):
            pattern, body = line.split(")", 1)
            arms = [part.strip().strip("\"'") for part in pattern.lstrip("(").split("|")]
            for following in lines[index + 1:index + 257]:
                # Parentheses in assignments/calls are part of the arm body,
                # not the start of the next case pattern.
                next_arm = re.match(r"^\s*\(?\s*[-a-zA-Z0-9_*?=|'\" ]+\)" , following)
                if ";;" in body or following.strip().startswith("esac") or next_arm:
                    break
                body += "\n" + following
            flags = [part.removesuffix("=*") for part in arms if re.fullmatch(r'--?[a-zA-Z0-9][a-zA-Z0-9_-]*(?:=\*)?', part)]
            if flags:
                takes_value = bool(re.search(r'\$(?:2\b|\{2\b)|\$\{1#', body)) or any(part.endswith("=*") for part in arms)
                # Shared handling does not make different long flags aliases:
                # wrappers often forward the original $1 or branch on its name.
                # A short/long pair remains a conventional alias declaration.
                groups = [[flag] for flag in flags] if sum(flag.startswith("--") for flag in flags) > 1 else [flags]
                for group in groups:
                    add(group, takes_value)
            elif not getopts:
                for name in arms:
                    if len(name) > 1 and re.fullmatch(r'[a-zA-Z][a-zA-Z0-9_-]*', name):
                        commands.append({"path": [name], "help": None})
        if re.search(r'\$(?:1\b|\{1\b)', line) and not line.startswith("#"):
            for flag in re.findall(r'[\'"](--?[a-zA-Z][a-zA-Z0-9_-]*)[\'"]', line):
                add([flag])
    return shell_option_ids(finish(options, commands, has_arguments=bool(re.search(r'\$(?:[1-9@*]|\{[1-9@*])', code))))


def read_usage_documents(root):
    documents = []
    for directory, local in [(os.path.dirname(os.path.abspath(root)), False), (root, True)]:
        for name in ("README.md", "README.rst", "README.txt", "README"):
            path = os.path.join(directory, name)
            if os.path.islink(path):
                continue
            try:
                with open(path, "rb") as stream:
                    documents.append((name if not local else "scripts/" + name,
                                      stream.read(MAX_SOURCE).decode("utf-8-sig", "replace"), local))
            except OSError:
                continue
    return documents


def add_documented_options(schema, relative, documents):
    targets = {"scripts/" + relative, "./scripts/" + relative}
    for filename, source, local in documents:
        fragments = re.findall(r"`([^`\n]+)`", source)
        fragments.extend(line.strip() for line in source.splitlines()
                         if re.match(r"^(?:[$>] )?(?:(?:python3?|bash|sh)\s+)?(?:\./)?scripts/", line.strip()))
        for fragment in fragments:
            try:
                lexer = shlex.shlex(fragment, posix=True, punctuation_chars=";&|<>")
                lexer.whitespace_split = True
                tokens = list(lexer)
            except ValueError:
                continue
            names = targets | ({relative, "./" + relative} if local else set())
            start = next((index + 1 for index, token in enumerate(tokens) if token in names), None)
            if start is None:
                continue
            index = start
            while index < len(tokens):
                token = tokens[index]
                if token in (";", "&&", "||", "|", ">", ">>", "<", "&", "--"):
                    break
                match = re.fullmatch(r"(--?[a-zA-Z][a-zA-Z0-9_-]*)(?:=(.*))?", token)
                if not match:
                    index += 1
                    continue
                flag, inline_value = match.groups()
                takes_value = inline_value is not None
                if not takes_value and index + 1 < len(tokens):
                    next_token = tokens[index + 1]
                    takes_value = not next_token.startswith("-") and next_token not in (";", "&&", "||", "|", ">", ">>", "<", "&")
                    if takes_value:
                        index += 1
                if not any(flag in value["flags"] for value in schema["options"]) and len(schema["options"]) < 64:
                    value = option([flag], takes_value=takes_value)
                    value.update(id=str(len(schema["options"])), help="Documented in " + filename)
                    schema["options"].append(value)
                index += 1
    schema["hasArguments"] = schema["hasArguments"] or bool(schema["options"])
    return schema


def analyze_directory(root):
    result, total = {}, 0
    documents = read_usage_documents(root)
    for directory, folders, files in os.walk(root, followlinks=False):
        if os.path.relpath(directory, root).count(os.sep) >= 16:
            folders[:] = []
        for name in sorted(files):
            path = os.path.join(directory, name)
            if not name.endswith((".sh", ".py")) or os.path.islink(path):
                continue
            try:
                with open(path, "rb") as stream:
                    source = stream.read(MAX_SOURCE).decode("utf-8", "replace")
                schema = python_options(source) if name.endswith(".py") else shell_options(source)
            except (OSError, ValueError, RecursionError):
                continue
            relative = os.path.relpath(path, root)
            schema = add_documented_options(schema, relative, documents)
            if name.endswith(".sh"):
                shell_option_ids(schema)
            size = len(json.dumps(schema))
            if total + size > 2 * 1024 * 1024 or len(result) >= 2000:
                return result
            total += size
            result[relative] = schema
    return result


if __name__ == "__main__":
    print(json.dumps(analyze_directory(sys.argv[1])))
