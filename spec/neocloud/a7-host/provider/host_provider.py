#!/usr/bin/env python3
"""A narrow, operator-configured Linux host provider for the Processes, Services and Terminal apps.

    python3 -I host_provider.py --config provider.json [--ready-file FILE]

It is a separate process the operator starts, not part of NeoCloud. It listens on 127.0.0.1 only and every request
needs `Authorization: Bearer <token>` whose SHA-256 equals `token_sha256` in the config (constant-time compare). It
refuses to run as root and answers only for the account it runs as (the approved local identity).

What it offers (and nothing else; any other route is 404, there is no run/exec endpoint and no agent surface):

  GET  /v1/machine                     boot id, uptime, load, CPU count, memory, kernel, and the scope it answers for
  GET  /v1/processes                   the processes of this provider's own tree (`process_scope`: "tree", or "account" for
                                       every process of the account), busiest first (ties: lower PID), each with an
                                       identity (boot id + PID + start time) that outlives a reused PID
  POST /v1/processes/<id>/terminate    SIGTERM  } only for a child this provider started from `fixtures.processes`, found by the
  POST /v1/processes/<id>/kill         SIGKILL  } identity it was given at start and signalled through its pidfd (else 409/403)
  GET  /v1/services                    one record per allowlisted name through the host service manager: loaded/active/sub, or
                                       `ok: false` with its own error (a name that cannot be read never fails the others)
  GET  /v1/services/<unit>             one allowlisted name; any other is 403 (read-only: no start/stop/enable/config)
  POST /v1/sessions                    open the ONE operator-selected terminal command on a PTY for a window
  GET  /v1/sessions/<id>/output        bounded, offset-addressed output (long-poll up to 2 s)
  POST /v1/sessions/<id>/input         bounded input
  POST /v1/sessions/<id>/resize        rows and columns
  DELETE /v1/sessions/<id>             tear it down: SIGHUP then SIGKILL to the session's group while its leader is unreaped, then
                                       reap the leader once

A session belongs to the `X-Window` value it was opened with; any other window gets 404 (no hint that it exists). Idle
sessions are reaped after `terminal.lease_seconds` without a poll. Standard library only, Linux only.
"""
import argparse, base64, hashlib, hmac, http.server, json, os, pty, re, select, signal, socketserver, struct, subprocess
import sys, termios, threading, time, fcntl

TICKS = os.sysconf("SC_CLK_TCK")
PAGE = os.sysconf("SC_PAGE_SIZE")
BOOT_ID = open("/proc/sys/kernel/random/boot_id").read().strip()


def log(msg):
    sys.stderr.write(f"[provider] {msg}\n")
    sys.stderr.flush()


# -- processes -----------------------------------------------------------------------------------------------------------


def read_stat(pid):
    """(comm, state, ppid, utime, stime, threads, start_ticks, rss_pages) or None if the process is gone."""
    try:
        raw = open(f"/proc/{pid}/stat", "rb").read().decode("utf-8", "replace")
    except OSError:
        return None
    left, right = raw.index("("), raw.rindex(")")
    comm, rest = raw[left + 1:right], raw[right + 2:].split()
    return comm, rest[0], int(rest[1]), int(rest[11]), int(rest[12]), int(rest[17]), int(rest[19]), int(rest[21])


def identity(pid, start):
    return f"{BOOT_ID[:8]}-{pid}-{start}"


def parse_identity(text):
    m = re.fullmatch(r"([0-9a-f]{8})-(\d{1,9})-(\d{1,20})", text)
    return (m.group(1), int(m.group(2)), int(m.group(3))) if m else None


# A pidfd names one process for ever: a signal sent through it can only reach that process, never a later one that was
# given the same number. `select` on it says the process has exited without reaping it, and waitid(P_PIDFD, WNOWAIT) reads
# its status the same way. So liveness checks never reap, and reaping (`Popen.wait`) happens in one place per child, under
# that child's lock, which every signal also takes.


def pidfd_exited(fd):
    return bool(select.select([fd], [], [], 0)[0])


def pidfd_wait(fd, timeout):
    return bool(select.select([fd], [], [], timeout)[0])


def pidfd_status(fd):
    """The exit status of an exited, unreaped child (n, or -signal), read without reaping it."""
    info = os.waitid(os.P_PIDFD, fd, os.WEXITED | os.WNOWAIT)
    return info.si_status if info.si_code == os.CLD_EXITED else -info.si_status


class Owned:
    """A child this provider started. It keeps the child's pidfd from the start and its identity from the start, and it is
    the only thing that signals or reaps it: both under `lock`, signals only while it is unreaped."""

    def __init__(self, label, argv, control):
        self.label, self.control = label, control
        self.lock = threading.Lock()
        self.proc = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                     start_new_session=True)
        self.pid = self.proc.pid
        self.pidfd = os.pidfd_open(self.pid)  # the child is ours and unreaped, so its number cannot have been reused yet
        self.start = read_stat(self.pid)[6]
        self.ident = identity(self.pid, self.start)
        self.reaped, self.returncode = False, None

    def exited(self):
        with self.lock:  # the pidfd is closed under this lock at the reap: never select on a descriptor that may be closing
            return self.reaped or pidfd_exited(self.pidfd)

    def _reap(self):  # the caller holds `lock`
        if not self.reaped:
            self.returncode = self.proc.wait()
            os.close(self.pidfd)
            self.reaped = True
        return self.returncode

    def reap_if_exited(self):
        with self.lock:
            if not self.reaped and pidfd_exited(self.pidfd):
                self._reap()
            return self.reaped

    def end(self, sig, wait):
        """(`gone`, `ended`, exit): gone when the process had already ended before this signal."""
        with self.lock:
            if self.reaped or pidfd_exited(self.pidfd):
                self._reap()
                return True, True, self.returncode
            try:
                signal.pidfd_send_signal(self.pidfd, sig)
            except ProcessLookupError:
                self._reap()
                return True, True, self.returncode
            if pidfd_wait(self.pidfd, wait):
                self._reap()
                return False, True, self.returncode
            return False, False, None

    def kill(self):
        with self.lock:
            if not self.reaped:
                if not pidfd_exited(self.pidfd):
                    try:
                        signal.pidfd_send_signal(self.pidfd, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                    pidfd_wait(self.pidfd, 5)
                self._reap()


class Processes:
    def __init__(self, uid, fixtures, scope="tree"):
        if scope not in ("tree", "account"):
            raise SystemExit("process_scope must be 'tree' (the provider and its descendants) or 'account'")
        self.uid, self.scope = uid, scope
        self.owned = {}  # identity -> Owned: the only processes this provider may signal
        for fx in fixtures:
            rec = Owned(fx["label"], fx["argv"], fx.get("control", True))
            self.owned[rec.ident] = rec
            log(f"fixture process {rec.label!r} started as pid {rec.pid} (control={rec.control})")

    def account_owns(self, pid):
        try:
            return os.stat(f"/proc/{pid}").st_uid == self.uid
        except OSError:
            return False

    def snapshot(self):
        for rec in self.owned.values():
            rec.reap_if_exited()  # a fixture that ended on its own is reaped here, under its lock, before it can be listed
        rows = []
        for entry in os.listdir("/proc"):
            if not entry.isdigit() or not self.account_owns(int(entry)):
                continue
            pid = int(entry)
            st = read_stat(pid)
            if not st:
                continue
            comm, state, ppid, ut, stt, threads, start, rss = st
            rec = self.owned.get(identity(pid, start))
            managed = bool(rec and rec.control and not rec.exited())
            rows.append({
                "id": identity(pid, start), "pid": pid, "ppid": ppid, "name": comm, "state": state, "threads": threads,
                "start_ticks": start, "cpu_ticks": ut + stt, "rss_kb": rss * PAGE // 1024, "managed": managed,
                "label": rec.label if managed else None,
            })
        if self.scope == "tree":  # only this provider and what descends from it
            parent = {r["pid"]: r["ppid"] for r in rows}
            def inside(pid):
                for _ in range(64):
                    if pid == os.getpid():
                        return True
                    pid = parent.get(pid)
                    if pid is None:
                        return False
                return False
            rows = [r for r in rows if inside(r["pid"])]
        rows.sort(key=lambda r: (-r["cpu_ticks"], r["pid"]))  # busiest first, ties by lower PID (decision 007)
        return rows

    def end(self, ident, sig):
        parsed = parse_identity(ident)
        if not parsed:
            return 400, {"error": "malformed-identity"}
        boot, pid, _ = parsed
        if boot != BOOT_ID[:8]:
            return 409, {"error": "stale-identity", "detail": "from another boot"}
        rec = self.owned.get(ident)  # by the identity the child was given when it started, never by a number alone
        if rec is None:
            if any(r.pid == pid for r in self.owned.values()):
                return 409, {"error": "stale-identity", "detail": "that PID is one of ours but not with that start time"}
            # Not started by this provider: refused whether or not the PID exists, whoever owns it.
            return 403, {"error": "not-managed", "detail": "this provider ends only the fixture processes its operator configured"}
        if not rec.control:
            return 403, {"error": "not-managed", "detail": "this fixture is observe-only"}
        gone, ended, code = rec.end(sig, 2)
        if gone:
            return 409, {"error": "stale-identity", "detail": "that process has already ended"}
        return 200, {"id": ident, "signal": signal.Signals(sig).name, "ended": ended, "exit": code}

    def close(self):
        for rec in self.owned.values():
            rec.kill()


def machine(uid):
    meminfo = {}
    for line in open("/proc/meminfo"):
        k, v = line.split(":", 1)
        meminfo[k] = int(v.split()[0])
    uname = os.uname()
    return {
        "boot_id": BOOT_ID, "kernel": uname.release, "arch": uname.machine, "cpus": os.cpu_count(),
        "uptime_s": float(open("/proc/uptime").read().split()[0]), "load": list(os.getloadavg()),
        "mem_total_kb": meminfo["MemTotal"], "mem_available_kb": meminfo["MemAvailable"],
        "scope": {"uid": uid, "answers_for": "the provider's own process tree (or its account, per process_scope)"},
    }


# -- services --------------------------------------------------------------------------------------------------------------

SHOW = ("Id", "Description", "LoadState", "ActiveState", "SubState", "UnitFileState", "MainPID")
SCM_STATES = {  # Win32_Service.State -> (active, sub): the service manager's own words, mapped to systemd's two-level state
    "Running": ("active", "running"), "Stopped": ("inactive", "stopped"), "Start Pending": ("activating", "start-pending"),
    "Stop Pending": ("deactivating", "stop-pending"), "Continue Pending": ("activating", "continue-pending"),
    "Pause Pending": ("active", "pause-pending"), "Paused": ("active", "paused"),
}
WINDOWS_ROOT = "/mnt/c/Windows"


def parse_show(text):
    out = {}
    for line in text.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            out[k] = v
    return out


def failure(name, load, error):
    return {"unit": name, "ok": False, "load": load, "active": None, "sub": None, "error": error}


class Services:
    """Read-only status of an operator allowlist through the host's service manager, one record per approved name, each with
    its own success or failure (`ok`, `error`): a name that cannot be read never disappears and never fails the others.

    `manager: "systemd"` (default): `systemctl show`. Whether the host booted systemd is decided as sd_booted(3) does:
    /run/systemd/system is a directory. Not booted is reported as unavailable, never as 'no units'.
    `manager: "windows-scm"`: the Windows Service Control Manager of the machine this Linux runs on, through WSL interop,
    for a Linux provider that serves a Windows host. It reads `Win32_Service` (Get-CimInstance, a query) for the exact
    allowlisted names in one fixed PowerShell command. It never calls sc.exe, Start/Stop/Set-Service or anything that
    changes a service, and it requests no elevation: it runs with whatever Windows token WSL interop gives this process, which was not inspected."""

    def __init__(self, cfg):
        self.kind = cfg.get("manager", "systemd")
        self.allow = list(cfg.get("allow", []))
        self.user_scope = bool(cfg.get("user_scope", False))
        if self.kind == "systemd":
            plain = r"[A-Za-z0-9:_.@-]{1,128}\.(service|socket|timer)"
        elif self.kind == "windows-scm":
            plain = r"[A-Za-z0-9_.-]{1,64}"
        else:
            raise SystemExit("services.manager must be 'systemd' or 'windows-scm'")
        for unit in self.allow:
            if not re.fullmatch(plain, unit):
                raise SystemExit(f"services.allow: {unit!r} is not a plain {self.kind} service name")

    def manager(self):
        if self.kind == "windows-scm":
            ps = f"{WINDOWS_ROOT}/System32/WindowsPowerShell/v1.0/powershell.exe"
            if not os.access(ps, os.X_OK):
                return {"kind": self.kind, "available": False, "reason": f"Windows interop is not available ({ps} cannot run)"}
            return {"kind": self.kind, "available": True, "reason": None}
        if not os.path.isdir("/run/systemd/system"):
            return {"kind": "systemd", "available": False,
                    "reason": "this host did not boot with systemd (/run/systemd/system is not a directory)"}
        return {"kind": "systemd", "available": True, "reason": None}

    def lookup(self, names):
        """One record per name, in order."""
        if self.kind == "windows-scm":
            return self._scm(names)
        return [self._systemd(n) for n in names]

    def _systemd(self, name):
        cmd = ["systemctl"] + (["--user"] if self.user_scope else []) + ["show", "--no-pager", "--property=" + ",".join(SHOW), "--", name]
        try:
            r = subprocess.run(cmd, capture_output=True, text=True, timeout=10, stdin=subprocess.DEVNULL)
        except (OSError, subprocess.TimeoutExpired) as e:
            return failure(name, None, f"lookup failed: {type(e).__name__}")
        if r.returncode != 0:
            return failure(name, None, (r.stderr.strip() or "systemctl failed")[:200])
        p = parse_show(r.stdout)
        load = p.get("LoadState")
        if load != "loaded":  # systemctl show answers 0 for a unit it does not know: that is a failed lookup, not a status
            return failure(name, load, f"the unit is {load or 'unreadable'}")
        return {"unit": name, "ok": True, "description": p.get("Description", ""), "load": load, "active": p.get("ActiveState"),
                "sub": p.get("SubState"), "enabled": p.get("UnitFileState"), "main_pid": int(p.get("MainPID", "0") or 0)}

    def _scm(self, names):
        ps = f"{WINDOWS_ROOT}/System32/WindowsPowerShell/v1.0/powershell.exe"
        listed = ",".join("'" + n + "'" for n in names)  # names are validated plain names: nothing to escape
        script = ("$ErrorActionPreference='Stop'; $n=@(" + listed + "); "
                  "$r=@(Get-CimInstance Win32_Service | Where-Object { $n -contains $_.Name } | "
                  "Select-Object Name,DisplayName,State,StartMode,ProcessId,ExitCode); ConvertTo-Json -InputObject $r -Compress")
        try:
            r = subprocess.run([ps, "-NoProfile", "-NonInteractive", "-Command", script], capture_output=True, text=True, timeout=30,
                               stdin=subprocess.DEVNULL)
            if r.returncode != 0:
                raise OSError((r.stderr.strip() or "powershell failed")[:200])
            rows = json.loads(r.stdout.strip() or "[]")
        except (OSError, ValueError, subprocess.TimeoutExpired) as e:
            return [failure(n, None, f"lookup failed: {e}") for n in names]
        by_name = {row["Name"].lower(): row for row in rows}
        out = []
        for n in names:
            row = by_name.get(n.lower())
            if row is None:
                out.append(failure(n, "not-found", "no such service on this machine"))
                continue
            state = SCM_STATES.get(row.get("State"))
            if state is None:
                out.append(failure(n, "loaded", f"unreadable state {row.get('State')!r}"))
                continue
            out.append({"unit": row["Name"], "ok": True, "description": row.get("DisplayName") or "", "load": "loaded",
                        "active": state[0], "sub": state[1], "enabled": (row.get("StartMode") or "").lower(),
                        "main_pid": int(row.get("ProcessId") or 0), "exit_code": row.get("ExitCode")})
        return out


# -- terminal --------------------------------------------------------------------------------------------------------------


class Session:
    """One PTY and the command on it. The command is a session leader, so its process group is the session's; the group is
    signalled only while the leader is unreaped (an unreaped leader pins the group number, so it cannot name anything else),
    and only under `lock`, which also guards every write to the PTY. The leader is reaped once, at teardown, after the group
    has been ended; a leader that exited on its own stays unreaped (its status read with WNOWAIT) until then."""

    def __init__(self, sid, window, argv, cwd, rows, cols, cap):
        self.id, self.window, self.cap = sid, window, cap
        self.master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        env = {"PATH": "/usr/bin:/bin", "TERM": "xterm-256color", "HOME": cwd, "LANG": "C.UTF-8"}  # nothing inherited
        self.proc = subprocess.Popen(argv, stdin=slave, stdout=slave, stderr=slave, cwd=cwd, env=env, start_new_session=True,
                                     close_fds=True, preexec_fn=lambda: fcntl.ioctl(0, termios.TIOCSCTTY, 0))
        os.close(slave)
        self.pidfd = os.pidfd_open(self.proc.pid)
        self.buf, self.base = bytearray(), 0  # output after the ring's start; `base` = absolute offset of buf[0]
        self.cv = threading.Condition()
        self.lock = threading.Lock()
        self.touched = time.time()
        self.closed = False
        self.returncode = None
        self.pump = threading.Thread(target=self._pump, daemon=True)
        self.pump.start()

    def exited(self):
        with self.lock:  # likewise: the pidfd is closed under this lock at teardown
            return self.closed or pidfd_exited(self.pidfd)

    def exit_code(self):
        with self.lock:
            if self.returncode is not None:
                return self.returncode
            if pidfd_exited(self.pidfd):
                return pidfd_status(self.pidfd)
            return None

    def _pump(self):
        while not self.closed:
            try:
                r, _, _ = select.select([self.master], [], [], 0.2)
                if self.closed:
                    break
                if r:
                    data = os.read(self.master, 4096)
                    if not data:
                        break
                    with self.cv:
                        self.buf += data
                        if len(self.buf) > self.cap:
                            drop = len(self.buf) - self.cap
                            del self.buf[:drop]
                            self.base += drop
                        self.cv.notify_all()
                elif self.exited():
                    break
            except OSError:
                break
        with self.cv:
            self.cv.notify_all()

    def read(self, after, wait):
        deadline = time.time() + wait
        with self.cv:
            while self.base + len(self.buf) <= after and not self.exited() and time.time() < deadline:
                self.cv.wait(max(0.0, min(0.2, deadline - time.time())))
            start = max(after, self.base)
            data = bytes(self.buf[start - self.base:])
            return start, data, self.base + len(self.buf)

    def write(self, data):
        with self.lock:
            if self.closed:
                raise OSError("session closed")
            os.write(self.master, data)

    def resize(self, rows, cols):
        # TIOCSWINSZ on the master is the whole resize: the kernel delivers SIGWINCH to the PTY's foreground group itself
        with self.lock:
            if self.closed:
                raise OSError("session closed")
            fcntl.ioctl(self.master, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

    def close(self):
        with self.lock:
            if self.closed:
                return
            self.closed = True  # from here nothing writes, and the pump stops
            pgid = self.proc.pid  # still the group's id: the leader is unreaped
            try:
                os.killpg(pgid, signal.SIGHUP)  # ask the group to end, as a closing terminal does
            except ProcessLookupError:
                pass
            pidfd_wait(self.pidfd, 2.0)
            try:
                os.killpg(pgid, signal.SIGKILL)  # then end what is left of the group, a leader that did not listen included
            except ProcessLookupError:
                pass
            pidfd_wait(self.pidfd, 5.0)
            self.returncode = self.proc.wait()  # the one reap
            os.close(self.pidfd)
        with self.cv:
            self.cv.notify_all()
        self.pump.join(2)  # the pump must be gone before the descriptor it reads is closed (the number could be reused)
        try:
            os.close(self.master)
        except OSError:
            pass


class Terminal:
    def __init__(self, cfg):
        self.cfg = cfg
        self.sessions, self.lock = {}, threading.Lock()
        self.max_sessions = int(cfg.get("max_sessions", 2))
        self.max_input = int(cfg.get("max_input", 4096))
        self.lease = float(cfg.get("lease_seconds", 30))
        self.opened = self.reaped = 0
        threading.Thread(target=self._reaper, daemon=True).start()

    def _reaper(self):
        while True:
            time.sleep(0.5)
            with self.lock:
                dead = [s for s in self.sessions.values() if time.time() - s.touched > self.lease]
                for s in dead:
                    del self.sessions[s.id]
            for s in dead:
                s.close()
                self.reaped += 1
                log(f"session {s.id} reaped after {self.lease}s without a poll")

    def open(self, window):
        with self.lock:
            for s in self.sessions.values():
                if s.window == window:
                    s.touched = time.time()
                    return 200, s, True  # reconnect: the window's one session
            if len(self.sessions) >= self.max_sessions:
                return 429, None, False
            sid = base64.urlsafe_b64encode(os.urandom(18)).decode().rstrip("=")
            s = Session(sid, window, self.cfg["command"], self.cfg["cwd"], 24, 80, int(self.cfg.get("max_buffer", 65536)))
            self.sessions[sid] = s
            self.opened += 1
            return 201, s, False

    def get(self, sid, window):
        with self.lock:
            s = self.sessions.get(sid)
        return s if s and s.window == window else None

    def drop(self, sid):
        with self.lock:
            return self.sessions.pop(sid, None)

    def close(self):
        with self.lock:
            sessions, self.sessions = list(self.sessions.values()), {}
        for s in sessions:
            s.close()


# -- http ----------------------------------------------------------------------------------------------------------------

WINDOW = re.compile(r"[A-Za-z0-9:_-]{8,96}")


class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True
    allow_reuse_address = True


def make_handler(state):
    class H(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"
        server_version = "a7-host-provider"

        def log_message(self, *a):
            pass

        def send(self, status, body):
            raw = json.dumps(body).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(raw)

        def authed(self):
            header = self.headers.get("Authorization", "")
            m = re.fullmatch(r"Bearer ([0-9a-f]{64})", header)
            ok = bool(m) and hmac.compare_digest(hashlib.sha256(m.group(1).encode()).hexdigest(), state["token_sha256"])
            state["counts"]["authorized" if ok else "refused_auth"] += 1
            return ok

        def body(self, limit=8192):
            if len(self.raw) > limit:
                return None
            try:
                doc = json.loads(self.raw or b"{}")
            except ValueError:
                return None
            return doc if isinstance(doc, dict) else None

        def handle_any(self, method):
            # The body is always read in full before any answer, so a refused request cannot leave bytes on a kept-alive
            # connection to be misread as the next request. A body too large to read closes the connection instead.
            n = int(self.headers.get("Content-Length") or 0)
            if n > 65536:
                self.close_connection = True
                return self.send(413, {"error": "too-large"})
            self.raw = self.rfile.read(n) if n else b""
            if self.client_address[0] != "127.0.0.1":
                return self.send(403, {"error": "loopback-only"})
            if not self.authed():
                return self.send(401, {"error": "unauthorized"})
            path = self.path.split("?")[0]
            query = dict(p.split("=", 1) for p in self.path.split("?", 1)[1].split("&") if "=" in p) if "?" in self.path else {}
            try:
                self.route(method, path, query)
            except Exception as e:  # a bug must not kill the thread silently
                log(f"error {method} {path}: {type(e).__name__}: {e}")
                self.send(500, {"error": "provider-error"})

        def route(self, method, path, query):
            procs, svc, term = state["procs"], state["services"], state["terminal"]
            if method == "GET" and path == "/v1/machine":
                return self.send(200, machine(state["uid"]))
            if method == "GET" and path == "/v1/processes":
                return self.send(200, {"scope": {"uid": state["uid"], "tree": state["procs"].scope == "tree"}, "boot_id": BOOT_ID[:8], "processes": procs.snapshot()})
            m = re.fullmatch(r"/v1/processes/([0-9a-f-]+)/(terminate|kill)", path)
            if method == "POST" and m:
                status, doc = procs.end(m.group(1), signal.SIGTERM if m.group(2) == "terminate" else signal.SIGKILL)
                state["counts"]["end_" + str(status)] = state["counts"].get("end_" + str(status), 0) + 1
                return self.send(status, doc)
            if method == "GET" and path == "/v1/services":
                mgr = svc.manager()
                if not mgr["available"]:
                    return self.send(503, {"error": "service-manager-unavailable", "manager": mgr})
                rows = svc.lookup(svc.allow)
                return self.send(200, {"manager": mgr, "services": rows, "failed": sum(1 for r in rows if not r["ok"])})
            m = re.fullmatch(r"/v1/services/([^/]+)", path)
            if method == "GET" and m:
                if m.group(1) not in svc.allow:
                    return self.send(403, {"error": "service-not-approved"})
                mgr = svc.manager()
                if not mgr["available"]:
                    return self.send(503, {"error": "service-manager-unavailable", "manager": mgr})
                return self.send(200, svc.lookup([m.group(1)])[0])
            if path.startswith("/v1/sessions"):
                return self.sessions(method, path, query, term)
            self.send(404, {"error": "not-found"})

        def sessions(self, method, path, query, term):
            window = self.headers.get("X-Window", "")
            if not WINDOW.fullmatch(window):
                return self.send(400, {"error": "bad-window"})
            if method == "POST" and path == "/v1/sessions":
                body = self.body()
                if body is None or body:
                    return self.send(422, {"error": "no-options", "detail": "a session takes no options: the command is the operator's"})
                status, s, again = term.open(window)
                if s is None:
                    return self.send(status, {"error": "too-many-sessions"})
                return self.send(status, {"id": s.id, "reconnected": again})
            m = re.fullmatch(r"/v1/sessions/([A-Za-z0-9_-]+)(?:/(output|input|resize))?", path)
            s = term.get(m.group(1), window) if m else None
            if not m or s is None:
                return self.send(404, {"error": "no-such-session"})
            s.touched = time.time()
            op = m.group(2)
            if method == "DELETE" and op is None:
                term.drop(s.id)
                s.close()
                return self.send(200, {"closed": True, "exit": s.exit_code()})
            if method == "GET" and op == "output":
                try:
                    after = max(0, int(query.get("after", "0")))
                except ValueError:
                    return self.send(400, {"error": "bad-offset"})
                start, data, nxt = s.read(after, 2.0)
                code = s.exit_code()
                return self.send(200, {"from": start, "next": nxt, "data": base64.b64encode(data).decode(),
                                       "state": "running" if code is None else "exited", "exit": code,
                                       "truncated": start > after})
            if method == "POST" and op == "input":
                body = self.body(16384)
                if body is None or set(body) != {"data"} or not isinstance(body["data"], str):
                    return self.send(400, {"error": "bad-body"})
                try:
                    raw = base64.b64decode(body["data"], validate=True)
                except ValueError:
                    return self.send(400, {"error": "bad-base64"})
                if len(raw) > term.max_input:
                    return self.send(413, {"error": "input-too-large", "max": term.max_input})
                if s.exit_code() is not None:
                    return self.send(409, {"error": "session-ended"})
                try:
                    s.write(raw)
                except OSError:
                    return self.send(409, {"error": "session-ended"})
                return self.send(200, {"accepted": len(raw)})
            if method == "POST" and op == "resize":
                body = self.body()
                rows, cols = (body or {}).get("rows"), (body or {}).get("cols")
                if not (isinstance(rows, int) and isinstance(cols, int) and 1 <= rows <= 200 and 1 <= cols <= 500):
                    return self.send(422, {"error": "bad-size"})
                try:
                    s.resize(rows, cols)
                except OSError:
                    return self.send(409, {"error": "session-ended"})
                return self.send(200, {"rows": rows, "cols": cols})
            self.send(405, {"error": "method-not-allowed"})

        def do_GET(self): self.handle_any("GET")
        def do_POST(self): self.handle_any("POST")
        def do_DELETE(self): self.handle_any("DELETE")

    return H


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--config", required=True)
    ap.add_argument("--ready-file")
    a = ap.parse_args()
    cfg = json.load(open(a.config))
    if os.geteuid() == 0:
        raise SystemExit("refusing to run as root: the provider answers for an unprivileged account")
    if not re.fullmatch(r"[0-9a-f]{64}", cfg.get("token_sha256", "")):
        raise SystemExit("config.token_sha256 must be the SHA-256 of the bearer, as 64 hex characters")
    state = {"uid": os.geteuid(), "token_sha256": cfg["token_sha256"], "counts": {"authorized": 0, "refused_auth": 0},
             "procs": Processes(os.geteuid(), cfg.get("fixtures", {}).get("processes", []), cfg.get("process_scope", "tree")),
             "services": Services(cfg.get("services", {})), "terminal": Terminal(cfg["terminal"])}
    srv = Server(("127.0.0.1", int(cfg.get("port", 0))), make_handler(state))
    port = srv.server_address[1]
    log(f"listening on 127.0.0.1:{port} as uid {state['uid']}")
    if a.ready_file:
        tmp = a.ready_file + ".tmp"
        json.dump({"port": port, "pid": os.getpid(), "uid": state["uid"], "boot_id": BOOT_ID[:8],
                   "fixtures": {str(r.pid): [r.label, r.control] for r in state["procs"].owned.values()}}, open(tmp, "w"))
        os.replace(tmp, a.ready_file)

    def stop(*_):
        threading.Thread(target=srv.shutdown, daemon=True).start()

    def dump(*_):  # SIGUSR1: print the counters (the harness reads them; no network route exposes them)
        log("stats: " + json.dumps({**state["counts"], "sessions_opened": state["terminal"].opened,
                                    "sessions_reaped": state["terminal"].reaped}))

    signal.signal(signal.SIGUSR1, dump)
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    try:
        srv.serve_forever()
    finally:
        state["terminal"].close()
        state["procs"].close()
        log("stopped: " + json.dumps({**state["counts"], "sessions_opened": state["terminal"].opened,
                                       "sessions_reaped": state["terminal"].reaped}))


if __name__ == "__main__":
    main()
