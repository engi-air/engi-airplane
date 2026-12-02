#!/usr/bin/env python3
"""Rebuild/restart the local macOS monitor, preserving web access and dev assets."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import signal
import subprocess
import sys
import time


def run(arguments, *, cwd=None, env=None, capture=False, timeout=None):
    return subprocess.run(
        [str(value) for value in arguments], cwd=cwd, env=env,
        text=True, capture_output=capture, check=True, timeout=timeout,
    )


def resident_pids(binary):
    result = subprocess.run(
        ["/usr/bin/pgrep", "-f", "^" + re.escape(str(binary)) + "$"],
        text=True, capture_output=True, check=False,
    )
    if result.returncode not in (0, 1):
        raise RuntimeError("Cannot identify the local monitor process.")
    return [int(value) for value in result.stdout.split()]


def web(binary, *arguments):
    result = run([binary, "web", *arguments], capture=True, timeout=45)
    # CLI output may begin with a pairing QR. Never echo that output or tokens.
    start = result.stdout.find("{")
    if start < 0:
        raise RuntimeError("The monitor returned an invalid web status.")
    return json.loads(result.stdout[start:])


def signing_identity(bundle):
    explicit = os.environ.get("AI_AGENT_MONITOR_SIGN_IDENTITY")
    if explicit is not None:
        if not explicit.strip():
            raise RuntimeError("AI_AGENT_MONITOR_SIGN_IDENTITY must not be empty.")
        return explicit
    if not bundle.exists():
        return "-"
    signature = subprocess.run(
        ["/usr/bin/codesign", "-dv", "--verbose=4", str(bundle)],
        text=True, capture_output=True, check=False,
    )
    authority = re.search(r"^Authority=(.+)$", signature.stderr, re.MULTILINE)
    if authority is None:
        return "-"
    identities = run(
        ["/usr/bin/security", "find-identity", "-v", "-p", "codesigning"],
        capture=True, timeout=15,
    ).stdout
    for identity_hash, name in re.findall(r'\b([0-9A-Fa-f]{40}) "([^"]+)"', identities):
        if name == authority.group(1):
            return identity_hash
    raise RuntimeError(
        "The current app's signing certificate is unavailable. "
        "Set AI_AGENT_MONITOR_SIGN_IDENTITY explicitly before rebuilding."
    )


def build_bundle(root, bundle):
    environment = dict(os.environ)
    environment["AI_AGENT_MONITOR_SIGN_IDENTITY"] = signing_identity(bundle)
    print("Building the release executable…", flush=True)
    arguments = ["cargo", "build", "--release", "--offline", "--locked",
                 "--message-format=json-render-diagnostics"]
    executable = None
    with subprocess.Popen(arguments, cwd=root, stdout=subprocess.PIPE,
                          text=True, env=environment) as process:
        for line in process.stdout:
            message = json.loads(line)
            if (message.get("reason") == "compiler-artifact"
                    and message.get("target", {}).get("name") == "AIAgentMonitor"
                    and message.get("executable")):
                executable = Path(message["executable"])
            if message.get("reason") == "compiler-message":
                diagnostic = message.get("message", {}).get("rendered")
                if diagnostic:
                    print(diagnostic, end="", file=sys.stderr)
        code = process.wait()
    if code:
        raise RuntimeError("Build failed; the running monitor was left untouched.")
    if executable is None:
        raise RuntimeError("Cargo did not report an AIAgentMonitor executable.")
    print("Bundling and signing…", flush=True)
    run([executable, "bundle"], cwd=root, env=environment)
    run(["/usr/bin/codesign", "--verify", "--deep", "--strict", bundle])


def wait_until(test, timeout, description):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if test():
            return
        time.sleep(0.2)
    raise RuntimeError("Timed out waiting for " + description + ".")


def restore_web(binary, listen, directory):
    status = web(binary, "status")
    if not status.get("running"):
        status = web(binary, "start", "--listen", listen)
    if directory:
        status = web(binary, "dev", "--directory", directory)
    if not status.get("running"):
        raise RuntimeError("The restarted monitor did not restore web access.")
    return status


def restart(root, arguments):
    bundle = root / "build/AI Agent Monitor.app"
    binary = bundle / "Contents/MacOS/AIAgentMonitor"
    if arguments.dry_run:
        pids = resident_pids(binary)
        status = web(binary, "status") if pids else {}
        print("Dry run: no build, signing, stop or launch commands will run.")
        print("App:", bundle)
        print("Process:", ", ".join(map(str, pids)) or "not running")
        print("Build:", "skip" if arguments.no_build else "release, offline, locked; bundle and verify")
        print("Web:", "restore" if status.get("running") else "start on 0.0.0.0:8765" if arguments.web_dev else "off")
        mode = "repository" if arguments.web_dev else "bundled" if arguments.bundled_web else status.get("assets", {}).get("mode", "bundled")
        print("Web assets:", mode)
        return
    if not arguments.no_build:
        build_bundle(root, bundle)
    elif not binary.is_file():
        raise RuntimeError("The app bundle does not exist. Run without --no-build first.")
    else:
        run(["/usr/bin/codesign", "--verify", "--deep", "--strict", bundle])
    # Read live settings after building, so changes made during compilation win.
    pids = resident_pids(binary)
    if len(pids) > 1:
        raise RuntimeError("Multiple local monitor processes found; none were stopped.")
    previous = web(binary, "status") if pids else {}
    use_web = previous.get("running", False) or arguments.web_dev
    listen = previous.get("listen", "0.0.0.0:8765")
    assets = previous.get("assets", {})
    directory = root if arguments.web_dev else (
        assets.get("directory") if assets.get("mode") == "repository" else None)
    if arguments.bundled_web:
        directory = None
    if directory and not Path(directory).is_dir():
        raise RuntimeError("The saved web development directory is missing; nothing was stopped.")
    stopped_web = False
    try:
        if previous.get("running"):
            print("Stopping web access and managed tunnels…", flush=True)
            web(binary, "stop")
            stopped_web = True
        if pids:
            pid = pids[0]
            # Do not signal a reused PID or any agent/app-server process.
            if pid in resident_pids(binary):
                print("Stopping monitor PID", pid, flush=True)
                os.kill(pid, signal.SIGTERM)
                wait_until(lambda: pid not in resident_pids(binary), 15, "the monitor to stop")
        print("Starting monitor…", flush=True)
        launch = ["/usr/bin/open", "-g"]
        if directory:
            launch += ["--env", "AAM_WEB_DEV_DIR=" + str(directory)]
        run(launch + [bundle])
        wait_until(lambda: bool(resident_pids(binary)), 15, "the monitor to start")
        # Also wait for IPC readiness. This CLI command has its own bounded retry.
        web(binary, "status")
        if use_web:
            print("Restoring web access" + (" with repository assets…" if directory else "…"), flush=True)
            status = restore_web(binary, listen, directory)
            stopped_web = False
            for provider in ("tunnel", "ngrok", "tuna"):
                state = status.get(provider, {})
                if state.get("enabled"):
                    print(state.get("provider", provider) + ": " + state.get("status", "unknown"))
        with (bundle / "Contents/Info.plist").open("rb") as file:
            info = plistlib.load(file)
        print("Running {}+{}".format(info["CFBundleShortVersionString"], info["CFBundleVersion"]))
    except BaseException:
        if stopped_web and resident_pids(binary):
            try:
                restore_web(binary, listen, directory)
                print("Web access restored after the interrupted restart.", file=sys.stderr)
            except Exception:
                print("Web access needs to be restored manually in Settings → Web.", file=sys.stderr)
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--no-build", action="store_true", help="Restart the existing signed app without building or bundling")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--web-dev", action="store_true", help="Enable this checkout's web assets; start web access on 0.0.0.0:8765 if off")
    mode.add_argument("--bundled-web", action="store_true", help="Restore bundled web assets instead of the saved dev directory")
    parser.add_argument("--dry-run", action="store_true", help="Inspect the process and web mode without changing anything")
    arguments = parser.parse_args()
    if platform.system() != "Darwin":
        parser.error("This script is for macOS.")
    root = Path(__file__).resolve().parent.parent
    (root / "build").mkdir(exist_ok=True)
    with (root / "build/restart.lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            parser.error("Another restart is already in progress.")
        restart(root, arguments)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("Restart interrupted.", file=sys.stderr)
        sys.exit(130)
    except (RuntimeError, OSError, ValueError, subprocess.SubprocessError) as error:
        print("Restart failed: " + str(error), file=sys.stderr)
        sys.exit(1)
