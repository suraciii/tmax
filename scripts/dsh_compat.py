#!/usr/bin/env python3
"""Boot the tmax DSH plugin in a temporary profile and check its surfaces.

For each DSH executable this creates a temporary DSH home, links this checkout
into a ``web`` profile, boots ``dsh web`` on a loopback port, authenticates with
the printed token, and checks:

* the boot manifest lists a ``tmax`` client entry;
* the client entry is served and carries the expected loader registration;
* ``GET /_tmax/state`` answers 200 with a numeric ``schemaVersion``;
* the state reports the optional DSH capabilities this load resolved.

It needs no tmax store: a missing tmax executable is a typed blocker, not a
boot failure. This is the compatibility gate to run when a new DSH release
appears; a real break fails a check here instead of needing a release first.

The client check proves the artifact is served with its registration; executing
the factory and calling ``apply`` are covered by ``just test-plugin`` and the
manual browser pass recorded in the plugin README.
"""

from __future__ import annotations

import argparse
import html as html_module
import http.cookiejar
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
TOKEN_RE = re.compile(r"https?://[^\s]+/\?token=[A-Za-z0-9_-]+")
# The plugin row already exists in the bundle patch; this layer replaces its
# whole config, so give the probe a guaranteed-missing executable and no timer.
PATCH = """\
- id: tmax
  config:
    tmaxPath: {missing}
    refreshSeconds: 3600
"""


class CheckError(RuntimeError):
    """One DSH surface did not answer as the plugin expects."""


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def run(command: list[str], *, cwd: Path, env: dict[str, str], timeout: float) -> str:
    try:
        completed = subprocess.run(
            command,
            cwd=str(cwd),
            env=env,
            text=True,
            capture_output=True,
            timeout=timeout,
        )
    except subprocess.TimeoutExpired as error:
        raise CheckError(f"{' '.join(command)} timed out after {timeout:.0f}s") from error
    if completed.returncode != 0:
        tail = "\n".join((completed.stdout + completed.stderr).splitlines()[-20:])
        raise CheckError(f"{' '.join(command)} exited {completed.returncode}\n{tail}")
    return completed.stdout


def install(plugin: Path, dsh: str, home: Path, env: dict[str, str], timeout: float) -> None:
    run(
        [dsh, "plugin", "--profile", "web", "add", f"link:{plugin}"],
        cwd=plugin,
        env=env,
        timeout=timeout,
    )
    patch = home / "profiles" / "web" / "cordis.patch.yml"
    if not patch.is_file():
        raise CheckError(f"the profile did not create {patch}")
    # A path under the temporary home cannot exist, unlike a fixed absolute
    # path a host could happen to have; the plugin must report its absence.
    patch.write_text(PATCH.format(missing=home / "missing-tmax"), encoding="utf-8")


class Server:
    """A booted ``dsh web`` process whose token URL is known."""

    def __init__(self, process: subprocess.Popen[str], token_url: str, lines: list[str]):
        self.process = process
        self.token_url = token_url
        self.lines = lines

    @property
    def base(self) -> str:
        parsed = urllib.parse.urlsplit(self.token_url)
        return f"{parsed.scheme}://{parsed.netloc}/"


def boot(dsh: str, home: Path, port: int, env: dict[str, str], timeout: float) -> Server:
    command = [
        dsh,
        "--profile",
        "web",
        "--host",
        "127.0.0.1",
        "--port",
        str(port),
        "--no-open",
        "--trusted-host",
        "127.0.0.1",
    ]
    process = subprocess.Popen(
        command,
        cwd=str(REPO_ROOT),
        env=env,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        bufsize=1,
    )
    output: list[str] = []
    lock = threading.Lock()

    def collect() -> None:
        assert process.stdout is not None
        for line in process.stdout:
            with lock:
                output.append(line.rstrip("\n"))

    threading.Thread(target=collect, daemon=True).start()
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        with lock:
            lines = list(output)
        for line in lines:
            match = TOKEN_RE.search(line)
            if match is not None:
                return Server(process, match.group(0), lines)
        if process.poll() is not None:
            break
        time.sleep(0.2)
    process.kill()
    process.wait(timeout=10)
    with lock:
        lines = list(output)
    tail = "\n".join(lines[-20:]) or "(no output)"
    raise CheckError(f"dsh web did not print a token URL within {timeout:.0f}s\n{tail}")


class Client:
    """A loopback HTTP client that authenticates through the token URL."""

    def __init__(self) -> None:
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(
            urllib.request.ProxyHandler({}),
            urllib.request.HTTPCookieProcessor(self.jar),
        )

    def get(self, url: str, timeout: float = 15) -> tuple[int, str]:
        try:
            with self.opener.open(url, timeout=timeout) as response:
                return response.status, response.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as error:
            return error.code, error.read().decode("utf-8", "replace")


def check_state(client: Client, server: Server) -> dict:
    status, body = client.get(server.base + "_tmax/state")
    if status != 200:
        raise CheckError(f"GET /_tmax/state returned {status}: {body[:300]}")
    try:
        state = json.loads(body)
    except json.JSONDecodeError as error:
        raise CheckError(f"GET /_tmax/state was not JSON: {body[:300]}") from error
    if not isinstance(state.get("schemaVersion"), int):
        raise CheckError("the state has no integer schemaVersion")
    if state.get("ok") is not False:
        raise CheckError(
            f"the state reports ok={state.get('ok')!r} even though the configured "
            "tmax executable does not exist"
        )
    errors = state.get("errors")
    if not isinstance(errors, list) or not any(
        isinstance(error, dict)
        and error.get("section") == "projection"
        and error.get("code") == "tmax_unavailable"
        for error in errors
    ):
        raise CheckError(f"the state does not name the missing tmax executable: {errors!r}")
    compatibility = state.get("diagnostics", {}).get("compatibility")
    if not isinstance(compatibility, dict):
        raise CheckError("the state has no diagnostics.compatibility section")
    surfaces = compatibility.get("surfaces")
    expected = {"loader", "credentials", "tools", "entryParser"}
    if not isinstance(surfaces, dict) or set(surfaces) != expected:
        raise CheckError(f"diagnostics.compatibility.surfaces is not {sorted(expected)}: {surfaces!r}")
    for name, value in surfaces.items():
        if value not in ("available", "unavailable"):
            raise CheckError(f"compatibility surface {name} is {value!r}")
    return state


def check_client(client: Client, server: Server) -> str:
    """Check the served client artifact; factory execution stays with the tests."""
    status, page = client.get(server.base)
    if status != 200:
        raise CheckError(f"GET / returned {status}")
    marker = 'globalThis["__DSH_BOOT__"]'
    at = page.find(marker)
    if at < 0:
        # Older releases assigned the same object through a bare global.
        at = page.find("__DSH_BOOT__")
    if at < 0:
        raise CheckError("the served page carries no __DSH_BOOT__ manifest")
    brace = page.find("{", at)
    if brace < 0:
        raise CheckError("the boot manifest is not a JSON object")
    try:
        boot, _ = json.JSONDecoder().raw_decode(page[brace:])
    except json.JSONDecodeError as error:
        raise CheckError(f"the boot manifest is not valid JSON: {error}") from error
    entries = boot.get("entries") if isinstance(boot, dict) else None
    entry = next((item for item in entries or [] if item.get("id") == "tmax"), None)
    if entry is None:
        raise CheckError("the boot manifest lists no tmax client entry")
    url = html_module.unescape(str(entry.get("url", "")))
    if not url:
        raise CheckError("the tmax client entry carries no URL")
    status, body = client.get(urllib.parse.urljoin(server.base, url))
    if status != 200:
        raise CheckError(f"the tmax client entry returned {status}: {body[:300]}")
    if "__ModuleLoader__.load" not in body:
        raise CheckError("the tmax client entry does not register a module")
    if "factory(" not in body or ("id: 'tmax'" not in body and 'id: "tmax"' not in body):
        raise CheckError("the tmax client entry does not carry its loader registration")
    return url


def check_one(dsh: str, plugin: Path, timeout: float, keep: bool) -> str:
    version = run([dsh, "--version"], cwd=REPO_ROOT, env=os.environ.copy(), timeout=30).strip()
    home = Path(tempfile.mkdtemp(prefix="tmax-dsh-compat-"))
    env = os.environ.copy()
    env["DSH_HOME"] = str(home)
    server: Server | None = None
    try:
        install(plugin, dsh, home, env, timeout)
        server = boot(dsh, home, free_port(), env, timeout)
        client = Client()
        # The token URL sets the browser-session Cookie; `/` then serves the app.
        status, _ = client.get(server.token_url)
        if status != 200:
            raise CheckError(f"the token URL returned {status}")
        url = check_client(client, server)
        state = check_state(client, server)
        surfaces = state["diagnostics"]["compatibility"]["surfaces"]
        detail = " ".join(f"{name}={value}" for name, value in sorted(surfaces.items()))
        return f"{version} ({dsh}): PASS; client served {url}; schema {state['schemaVersion']}; {detail}"
    finally:
        if server is not None and server.process.poll() is None:
            server.process.terminate()
            try:
                server.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.process.kill()
                server.process.wait(timeout=10)
        if keep:
            print(f"kept DSH home: {home}", file=sys.stderr)
        else:
            shutil.rmtree(home, ignore_errors=True)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dsh",
        action="append",
        default=None,
        help="dsh executable to check (repeatable; default: dsh on PATH)",
    )
    parser.add_argument(
        "--plugin",
        type=Path,
        default=REPO_ROOT,
        help="plugin checkout to link (default: this repository)",
    )
    parser.add_argument("--timeout", type=float, default=60, help="seconds to wait for boot (default: 60)")
    parser.add_argument("--keep", action="store_true", help="keep each temporary DSH home")
    args = parser.parse_args(argv)

    dsh_paths = args.dsh or ["dsh"]
    plugin = args.plugin.resolve()
    if not (plugin / "dsh-plugin" / "index.js").is_file():
        parser.error(f"{plugin} does not look like the tmax checkout")
    failures = 0
    for dsh in dsh_paths:
        try:
            print(check_one(dsh, plugin, args.timeout, args.keep))
        except (CheckError, OSError) as error:
            failures += 1
            print(f"{dsh}: FAIL\n  {error}", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
