#pragma once

#include <QByteArray>

#include <fcntl.h>
#include <sys/file.h>
#include <unistd.h>

namespace expd_cli {

// Kernel-backed single-instance lock (`flock` on `$XDG_RUNTIME_DIR/expd.lock`).
// Uses O_CLOEXEC so launched apps/subprocesses never inherit the lock fd,
// and the kernel automatically releases it if the daemon crashes or is SIGKILLed.
class InstanceLock {
public:
    InstanceLock() = default;
    ~InstanceLock() { release(); }

    InstanceLock(const InstanceLock &) = delete;
    InstanceLock &operator=(const InstanceLock &) = delete;

    bool tryAcquire()
    {
        if (m_fd >= 0) {
            return true;
        }
        const QByteArray runtime = qgetenv("XDG_RUNTIME_DIR");
        const QByteArray path = (runtime.isEmpty() ? QByteArray("/tmp") : runtime) + "/expd.lock";
        const int fd = ::open(path.constData(), O_CREAT | O_RDWR | O_CLOEXEC, 0600);
        if (fd < 0) {
            return false;
        }
        if (::flock(fd, LOCK_EX | LOCK_NB) != 0) {
            ::close(fd);
            return false;
        }
        m_fd = fd;
        return true;
    }

    bool isHeld() const { return m_fd >= 0; }

    void release()
    {
        if (m_fd >= 0) {
            ::flock(m_fd, LOCK_UN);
            ::close(m_fd);
            m_fd = -1;
        }
    }

private:
    int m_fd = -1;
};

} // namespace expd_cli
