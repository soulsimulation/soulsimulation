#!/usr/bin/env python3
"""Runs one build job with a temporary folder of its own, and removes the folder when the job ends (#7833). Linux.

    job-temp.py --root <folder for job folders> run -- <command> [arguments]

TMPDIR, TMP and TEMP name the job's folder. The command's exit code is kept, and a stop (TERM, HUP, INT) is passed on.
When the command ends, passed or failed, what is left of its process group is ended and the folder is removed.

Nothing is removed while a process of the job still runs. This program is the job's reaper (PR_SET_CHILD_SUBREAPER), so a
process the job started and left behind, in a session of its own too, becomes its child and is seen here: then the folder
stays, and the line printed says so. No other process of the machine is asked anything: on a shared host some can't be
read, and the version that waited for all of them removed nothing (0 of 4,387 folders in a daily sweep on 22 Dec).

A server that outlives jobs (a compiler cache's) is started before this, with a temporary folder of its own.
"""
import ctypes
import json
import os
from pathlib import Path
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time

PR_SET_CHILD_SUBREAPER = 36
GRACE_S = 5  # between asking the job's processes to end and ending them


def root_dir(value):
    """The folder job folders are made in: ours, and nobody else's to write to."""
    root = Path(value).absolute()
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    st = root.lstat()
    if not stat.S_ISDIR(st.st_mode) or st.st_uid != os.getuid() or st.st_mode & 0o022:
        raise ValueError('the root must be a folder of this user that others cannot write to')
    return root.resolve()


def reap():
    """Collects the job's processes that have ended; True while any still runs."""
    while True:
        try:
            pid, _ = os.waitpid(-1, os.WNOHANG)
        except ChildProcessError:
            return False
        if pid == 0:
            return True


def end_group(pgid):
    """Ends what is left of the command's process group: asked first, then ended."""
    for sig, wait in ((signal.SIGTERM, GRACE_S), (signal.SIGKILL, GRACE_S)):
        try:
            os.killpg(pgid, sig)
            until = time.monotonic() + wait
            while time.monotonic() < until:
                reap()
                os.killpg(pgid, 0)
                time.sleep(0.05)
        except ProcessLookupError:
            return


def remove(path):
    """Removes the job's folder; a folder in it that forbids writing (a test's own) is opened first. Follows no link."""
    def again(function, name, _error):
        os.chmod(os.path.dirname(name), 0o700)
        if not os.path.islink(name) and os.path.isdir(name):
            os.chmod(name, 0o700)
            shutil.rmtree(name)
        else:
            os.unlink(name)
    shutil.rmtree(path, onerror=again)


def run(root, command):
    if ctypes.CDLL(None, use_errno=True).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) != 0:
        raise OSError(ctypes.get_errno(), 'prctl')
    path = Path(tempfile.mkdtemp(prefix='job-', dir=root))
    child, asked = None, None

    def stop(sig, _frame):
        nonlocal asked
        asked = asked or (sig, time.monotonic())
        if child:
            try:
                os.killpg(child.pid, sig)
            except ProcessLookupError:
                pass

    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, stop)
    code = 127
    try:
        child = subprocess.Popen(command, env=dict(os.environ, TMPDIR=str(path), TMP=str(path), TEMP=str(path)),
                                 start_new_session=True)
        while True:
            try:
                code = child.wait(timeout=0.5)
                break
            except subprocess.TimeoutExpired:
                if asked and time.monotonic() > asked[1] + GRACE_S:
                    os.killpg(child.pid, signal.SIGKILL)
        code = 128 + asked[0] if asked else 128 - code if code < 0 else code
    except FileNotFoundError as error:
        print(f'job-temp: {error.strerror}: {command[0]}', file=sys.stderr)
    finally:
        if child:
            end_group(child.pid)
        said = {'event': 'job-temp', 'removed': False}
        if reap():
            said['why'] = 'a process the job started still runs'
        else:
            try:
                remove(path)
                said['removed'] = True
            except OSError as error:
                said['why'] = f'{type(error).__name__} {error.errno}'
        print(json.dumps(said), file=sys.stderr, flush=True)
    return code


def main(args):
    if len(args) < 5 or args[0] != '--root' or args[2:4] != ['run', '--']:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        return run(root_dir(args[1]), args[4:])
    except (OSError, ValueError) as error:
        print(f'job-temp: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
