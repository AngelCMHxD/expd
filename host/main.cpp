#include "CliHelp.h"
#include "ImageProvider.h"
#include "InstanceLock.h"
#include "LayerWindow.h"
#include "ShellBridge.h"
#include "VideoDecode.h"
#include "WallpaperSurface.h"
#include "expressive_ffi.h"

#include <QDir>
#include <QEvent>
#include <QFileInfo>
#include <QGuiApplication>
#include <QLoggingCategory>
#include <QMetaObject>
#include <QPlatformSurfaceEvent>
#include <QPointer>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QUrl>

#include <chrono>
#include <csignal>
#include <cstdio>
#include <cstring>
#include <string>
#include <thread>

#ifdef __linux__
#include <malloc.h>
#include <sys/resource.h>
#endif

static QString findQmlRoot(const QString &appDir)
{
    const QString env = qEnvironmentVariable("EXPRESSIVE_QML_DIR");
    if (!env.isEmpty() && QFileInfo::exists(env + QStringLiteral("/Shell.qml"))) {
        return env;
    }
    const QStringList candidates = {
        appDir + QStringLiteral("/qml"),
        appDir + QStringLiteral("/../qml"),
        appDir + QStringLiteral("/../share/expd/qml"),
        QStringLiteral("/usr/share/expd/qml"),
        QDir::currentPath() + QStringLiteral("/qml"),
    };
    for (const QString &c : candidates) {
        if (QFileInfo::exists(c + QStringLiteral("/Shell.qml"))) {
            return QFileInfo(c).canonicalFilePath();
        }
    }
    return QDir::currentPath() + QStringLiteral("/qml");
}

namespace {

class SceneGraphErrorGuard final : public QObject
{
protected:
    bool eventFilter(QObject *obj, QEvent *ev) override
    {
        bool attach = false;
        if (ev->type() == QEvent::PlatformSurface) {
            auto *surfaceEv = static_cast<QPlatformSurfaceEvent *>(ev);
            attach = (surfaceEv->surfaceEventType() == QPlatformSurfaceEvent::SurfaceCreated);
        } else if (ev->type() == QEvent::Show) {
            attach = true;
        }
        if (attach) {
            if (auto *qw = qobject_cast<QQuickWindow *>(obj);
                qw && !qw->property("_expdSceneGraphGuarded").toBool())
            {
                qw->setProperty("_expdSceneGraphGuarded", true);
                QObject::connect(
                    qw,
                    &QQuickWindow::sceneGraphError,
                    qw,
                    [ptr = QPointer<QQuickWindow>(qw)](
                        QQuickWindow::SceneGraphError error,
                        const QString &message
                    ) {
                        if (!ptr) {
                            return;
                        }
                        const QString label = ptr->title().isEmpty()
                            ? ptr->objectName()
                            : ptr->title();
                        qWarning(
                            "QQuickWindow[%s]: scene graph error (%d): %s — closing window to prevent fatal abort",
                            label.toUtf8().constData(),
                            static_cast<int>(error),
                            message.toUtf8().constData()
                        );
                        QMetaObject::invokeMethod(
                            ptr.data(),
                            [ptr]() {
                                if (ptr) {
                                    ptr->hide();
                                    ptr->close();
                                }
                            },
                            Qt::QueuedConnection
                        );
                    }
                );
            }
        }
        return QObject::eventFilter(obj, ev);
    }
};

} // namespace

int main(int argc, char *argv[])
{
    std::signal(SIGPIPE, SIG_IGN);
#ifdef __linux__
    mallopt(M_ARENA_MAX, 2);
    mallopt(M_TRIM_THRESHOLD, 128 * 1024);
    {
        struct rlimit rl {};
        if (getrlimit(RLIMIT_NOFILE, &rl) == 0 && rl.rlim_cur < 65536) {
            rl.rlim_cur = std::min<rlim_t>(rl.rlim_max, 65536);
            setrlimit(RLIMIT_NOFILE, &rl);
        }
    }
#endif

    // Offline CLI help (`expd -h`, `expd --help`, `expd help [topic]`)
    if (argc >= 2 && (std::strcmp(argv[1], "-h") == 0 || std::strcmp(argv[1], "--help") == 0)) {
        expd_cli::printMainHelp();
        return 0;
    }
    if (argc >= 2 && std::strcmp(argv[1], "help") == 0) {
        expd_cli::printTopicHelp(argc >= 3 ? argv[2] : nullptr);
        return 0;
    }

    // Offline shell completions (`expd completions <fish|bash|zsh>`)
    if (argc >= 2 && std::strcmp(argv[1], "completions") == 0) {
        if (argc < 3) {
            expd_cli::printTopicHelp("completions");
            return 1;
        }
        return expd_cli::printCompletion(argv[2], argv[0]);
    }

    // Offline plugin help (`expd plugin`, `expd plugin help`, `expd plugin -h|--help`)
    if (argc == 2 && std::strcmp(argv[1], "plugin") == 0) {
        expd_cli::printTopicHelp("plugin");
        return 0;
    }
    if (argc >= 3 && std::strcmp(argv[1], "plugin") == 0 &&
        (std::strcmp(argv[2], "help") == 0 || std::strcmp(argv[2], "-h") == 0 ||
         std::strcmp(argv[2], "--help") == 0)) {
        expd_cli::printTopicHelp("plugin");
        return 0;
    }

    // Offline plugin validation (`expd plugin validate <path>`) works even when daemon is stopped.
    if (argc >= 4 && std::strcmp(argv[1], "plugin") == 0 && std::strcmp(argv[2], "validate") == 0) {
        char out[16384] = {};
        const int rc = es_plugin_validate(argv[3], out, sizeof(out));
        if (rc == 0) {
            std::printf("%s\n", out);
        } else {
            std::fprintf(stderr, "%s\n", out);
        }
        return rc;
    }

    // Fast-path CLI IPC client (`expd toggle launcher`, `stats`, `quit`, ...)
    if (argc >= 2 && argv[1][0] != '-') {
        std::string cmd;
        for (int i = 1; i < argc; ++i) {
            if (i > 1) cmd += ' ';
            cmd += argv[i];
        }
        char reply[16384] = {};
        if (es_send_cli_ipc(cmd.c_str(), reply, sizeof(reply)) == 0) {
            std::printf("%s\n", reply);
            return 0;
        }
        std::fprintf(stderr, "expd IPC error: daemon not running\n");
        return 1;
    }

    bool sideBySide = false;
    bool replace = false;
    for (int i = 1; i < argc; ++i) {
        if (std::strcmp(argv[i], "--side-by-side") == 0) {
            sideBySide = true;
        } else if (std::strcmp(argv[i], "--replace") == 0) {
            replace = true;
        } else {
            std::fprintf(stderr, "Unknown option: %s (run `expd --help` for usage)\n", argv[i]);
            return 1;
        }
    }

    expd_cli::InstanceLock instanceLock;
    if (!sideBySide || replace) {
        if (!instanceLock.tryAcquire()) {
            if (!replace) {
                std::fprintf(stderr, "expd is already running (use --replace to restart it)\n");
                return 0;
            }
            char reply[256] = {};
            const int ipcRc = es_send_cli_ipc("quit", reply, sizeof(reply));
            if (ipcRc != 0) {
                std::fprintf(stderr, "expd is already running, but failed to send quit via IPC\n");
                return 1;
            }
            constexpr int kMaxWaitMs = 5000;
            constexpr int kStepMs = 50;
            int waitedMs = 0;
            while (!instanceLock.tryAcquire() && waitedMs < kMaxWaitMs) {
                std::this_thread::sleep_for(std::chrono::milliseconds(kStepMs));
                waitedMs += kStepMs;
            }
            if (!instanceLock.isHeld()) {
                std::fprintf(stderr, "Timed out waiting for existing expd instance to exit\n");
                return 1;
            }
        }
    }

    // Default to Qt Quick's basic render loop on Wayland when an NVIDIA GPU/EGL
    // stack is detected: QSGThreadedRenderLoop spawns one QSGRenderThread per
    // LayerWindow and can deadlock the GUI thread in QWaitCondition::wait()
    // during expose / VT-switch / LockScreen teardown on NVIDIA EGL. Leave
    // AMD/Intel Mesa on Qt's default threaded render loop, and always respect
    // any explicit QSG_RENDER_LOOP override.
    if (qEnvironmentVariableIsEmpty("QSG_RENDER_LOOP")) {
        const bool isNvidia =
            QFileInfo::exists(QStringLiteral("/sys/module/nvidia")) ||
            qEnvironmentVariable("GBM_BACKEND") == QLatin1String("nvidia-drm") ||
            qEnvironmentVariable("__GLX_VENDOR_LIBRARY_NAME") == QLatin1String("nvidia");
        if (isNvidia) {
            qputenv("QSG_RENDER_LOOP", "basic");
        }
    }

    QLoggingCategory::setFilterRules(QStringLiteral("qt.gui.imageio.warning=false"));
    QQuickStyle::setStyle(QStringLiteral("Basic"));
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("expd"));
    app.setOrganizationName(QStringLiteral("expd"));
    app.setQuitOnLastWindowClosed(false);

    SceneGraphErrorGuard sgGuard;
    app.installEventFilter(&sgGuard);

    qmlRegisterType<LayerWindow>("Expressive", 1, 0, "LayerWindow");
    qmlRegisterType<WallpaperSurface>("Expressive", 1, 0, "WallpaperSurface");

    ShellBridge bridge(sideBySide, replace);
    LayerWindow::setPointerBridge(&bridge);
#ifdef EXPD_HAVE_FFMPEG
    es_core_set_video_wallpapers_enabled(1);
    es_core_set_video_poster_fn(&expdExtractVideoPoster);
#else
    es_core_set_video_wallpapers_enabled(0);
    es_core_set_video_poster_fn(nullptr);
#endif
    bridge.start();

    QQmlApplicationEngine engine;
    QObject::connect(&bridge, &ShellBridge::clearQmlCacheRequested, &engine, [&engine]() {
        engine.clearComponentCache();
    });
    engine.addImageProvider(QStringLiteral("expressive"), new ExpressiveImageProvider(&bridge));
    engine.rootContext()->setContextProperty(QStringLiteral("Core"), &bridge);

    const QString qmlRoot = findQmlRoot(QCoreApplication::applicationDirPath());
    engine.addImportPath(qmlRoot);

    const QUrl entryUrl = QUrl::fromLocalFile(qmlRoot + QStringLiteral("/Shell.qml"));
    QObject::connect(
        &engine,
        &QQmlApplicationEngine::objectCreationFailed,
        &app,
        []() { QCoreApplication::exit(1); },
        Qt::QueuedConnection
    );
    engine.load(entryUrl);

    if (engine.rootObjects().isEmpty()) {
        std::fprintf(stderr, "Failed to load %s\n", entryUrl.toString().toUtf8().constData());
        return 1;
    }

    return app.exec();
}
