import fcntl, os, select, signal, struct, sys, time
mnt, pid, ms = sys.argv[1], int(sys.argv[2]), sys.argv[3]
fd = os.open(mnt, os.O_RDONLY)
if ms == '-':
    p = select.poll(); p.register(os.pidfd_open(pid), select.POLLIN)
    if not p.poll(90000): sys.exit('it did not end at its point')
else:
    time.sleep(int(ms) / 1000)
fcntl.ioctl(fd, 0x8004587D, struct.pack('I', 2))
os.close(fd)
try: os.kill(pid, signal.SIGKILL)
except ProcessLookupError: pass
