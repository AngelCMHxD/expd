#include "ShellBridge.h"
#include "ImageProvider.h"

#include <QClipboard>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QScreen>
#include <QSet>
#include <QStandardPaths>
#include <QTextStream>
#include <QPainter>
#include <QPainterPath>
#include <QProcess>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMetaObject>
#include <QThread>

#ifdef __linux__
#include <malloc.h>
#endif
#ifdef Q_OS_UNIX
#include <unistd.h>
#endif
#include <algorithm>
#include <cmath>

static QString settingsLastTabPath()
{
    const QString cacheBase = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation);
    const QString dir = (cacheBase.isEmpty() ? QDir::homePath() + QStringLiteral("/.cache") : cacheBase)
        + QStringLiteral("/expd");
    return dir + QStringLiteral("/settings_last_tab");
}

static QString settingsReopenMarkerPath()
{
    const QString runtime = qEnvironmentVariable("XDG_RUNTIME_DIR");
    if (!runtime.isEmpty()) {
        return runtime + QStringLiteral("/expd-reopen-settings");
    }
#ifdef Q_OS_UNIX
    return QStringLiteral("/tmp/expd-reopen-settings-%1").arg(static_cast<qulonglong>(::getuid()));
#else
    return QStringLiteral("/tmp/expd-reopen-settings");
#endif
}

ShellBridge::ShellBridge(bool sideBySide, bool replace, QObject *parent)
    : QObject(parent)
    , m_sideBySide(sideBySide)
{
    m_systemIconTheme = QIcon::themeName();
    m_systemFallbackIconTheme = QIcon::fallbackThemeName();
    m_appliedIconTheme = m_systemIconTheme;
    ExpressiveImageProvider::setActiveIconTheme(m_appliedIconTheme);

    QFile tabFile(settingsLastTabPath());
    if (tabFile.open(QIODevice::ReadOnly | QIODevice::Text)) {
        const QString saved = QString::fromUtf8(tabFile.readAll()).trimmed();
        if (!saved.isEmpty()) {
            m_lastSettingsTab = saved;
        }
    }

    const QString markerPath = settingsReopenMarkerPath();
    QFileInfo markerInfo(markerPath);
    if (markerInfo.exists()) {
        if (replace) {
            const qint64 ageSecs = markerInfo.lastModified().secsTo(QDateTime::currentDateTimeUtc());
            if (ageSecs >= -2 && ageSecs <= 15) {
                QFile marker(markerPath);
                if (marker.open(QIODevice::ReadOnly | QIODevice::Text)) {
                    const QString tab = QString::fromUtf8(marker.readAll()).trimmed();
                    if (!tab.isEmpty()) {
                        m_reopenSettingsTab = tab;
                    }
                }
            }
        }
        QFile::remove(markerPath);
    }
}

QString ShellBridge::lastSettingsTab() const
{
    return m_lastSettingsTab.isEmpty() ? QStringLiteral("general") : m_lastSettingsTab;
}

void ShellBridge::saveLastSettingsTab(const QString &tab)
{
    const QString trimmed = tab.trimmed();
    if (trimmed.isEmpty() || trimmed == m_lastSettingsTab) {
        return;
    }
    m_lastSettingsTab = trimmed;
    const QString path = settingsLastTabPath();
    QDir().mkpath(QFileInfo(path).absolutePath());
    QFile f(path);
    if (f.open(QIODevice::WriteOnly | QIODevice::Truncate | QIODevice::Text)) {
        f.write(trimmed.toUtf8());
    }
}

void ShellBridge::markReopenSettingsOnReplace(const QString &tab) const
{
    const QString trimmed = tab.trimmed();
    const QString value = trimmed.isEmpty() ? lastSettingsTab() : trimmed;
    QFile f(settingsReopenMarkerPath());
    if (f.open(QIODevice::WriteOnly | QIODevice::Truncate | QIODevice::Text)) {
        f.write(value.toUtf8());
    }
}

ShellBridge::~ShellBridge()
{
    if (m_core) {
        es_core_stop(m_core);
        m_core = nullptr;
    }
}

void ShellBridge::start()
{
    if (m_core) {
        return;
    }
    m_core = es_core_start(&ShellBridge::rustCallback, this);
}

void ShellBridge::resetPointerMotionBudget()
{
    m_needMotionToReclaim = true;
    m_motionSinceReset = 0.0;
}

void ShellBridge::noteLayerPointerEnter(const void *win, const QString &screenName)
{
    if (screenName.isEmpty()) {
        return;
    }
    m_hoveredLayerWin = win;
    m_needMotionToReclaim = false;
    m_motionSinceReset = 0.0;
    m_lastPointerScreen = screenName;
    emit pointerScreenActivated(screenName);
}

void ShellBridge::noteLayerPointerMotion(const void *win, const QString &screenName, double movedPx)
{
    if (screenName.isEmpty()) {
        return;
    }
    m_hoveredLayerWin = win;
    if (screenName != m_lastPointerScreen) {
        m_needMotionToReclaim = false;
        m_motionSinceReset = 0.0;
        m_lastPointerScreen = screenName;
        emit pointerScreenActivated(screenName);
        return;
    }
    if (m_needMotionToReclaim && movedPx > 0.0) {
        m_motionSinceReset += movedPx;
        if (m_motionSinceReset >= 6.0) {
            m_needMotionToReclaim = false;
            m_motionSinceReset = 0.0;
            emit pointerScreenActivated(screenName);
        }
    }
}

void ShellBridge::noteLayerPointerClick(const void *win, const QString &screenName)
{
    if (screenName.isEmpty()) {
        return;
    }
    m_hoveredLayerWin = win;
    m_needMotionToReclaim = false;
    m_motionSinceReset = 0.0;
    m_lastPointerScreen = screenName;
    emit pointerScreenActivated(screenName);
}

void ShellBridge::noteLayerPointerLeave(const void *win, const QString &predictedScreenName)
{
    if (m_hoveredLayerWin == win) {
        m_hoveredLayerWin = nullptr;
    }
    if (!predictedScreenName.isEmpty()
        && (predictedScreenName != m_lastPointerScreen || m_needMotionToReclaim)) {
        m_needMotionToReclaim = false;
        m_motionSinceReset = 0.0;
        m_lastPointerScreen = predictedScreenName;
        emit pointerScreenActivated(predictedScreenName);
    }
}

void ShellBridge::noteLayerDestroyed(const void *win)
{
    if (m_hoveredLayerWin == win) {
        m_hoveredLayerWin = nullptr;
    }
}

void ShellBridge::rustCallback(
    void *userData,
    const char *topicPtr,
    size_t topicLen,
    const char *jsonPtr,
    size_t jsonLen
)
{
    auto *self = static_cast<ShellBridge *>(userData);
    if (!self) {
        return;
    }
    QByteArray topic(topicPtr, static_cast<qsizetype>(topicLen));
    QByteArray payload(jsonPtr, static_cast<qsizetype>(jsonLen));

    if (QThread::currentThread() == self->thread()) {
        self->handleEventOnMain(topic, payload);
    } else {
        QMetaObject::invokeMethod(
            self,
            [self, topic, payload]() { self->handleEventOnMain(topic, payload); },
            Qt::QueuedConnection
        );
    }
}

void ShellBridge::handleEventOnMain(const QByteArray &topic, const QByteArray &jsonBytes)
{
    const QJsonDocument doc = QJsonDocument::fromJson(jsonBytes);

    if (topic == "palette") {
        m_palette = doc.object().toVariantMap();
        emit paletteChanged();
    } else if (topic == "config") {
        m_config = doc.object().toVariantMap();
        applyIconTheme(m_config.value(QStringLiteral("iconTheme")).toString().trimmed());
        emit configChanged();
    } else if (topic == "deps") {
        m_deps = doc.object().toVariantMap();
        emit depsChanged();
    } else if (topic == "templates") {
        m_templates = doc.object().toVariantMap();
        emit templatesChanged();
    } else if (topic == "compositor") {
        const QVariantMap next = doc.object().toVariantMap();
        if (!next.value(QStringLiteral("ok"), true).toBool() && !m_compositor.isEmpty()) {
            m_compositor.insert(QStringLiteral("ok"), false);
            m_compositor.insert(QStringLiteral("saved"), false);
            m_compositor.insert(QStringLiteral("error"), next.value(QStringLiteral("error")));
            m_compositor.insert(QStringLiteral("_errSeq"), m_compositor.value(QStringLiteral("_errSeq")).toInt() + 1);
        } else {
            m_compositor = next;
        }
        emit compositorChanged();
    } else if (topic == "displays") {
        m_displays = doc.object().toVariantMap();
        emit displaysChanged();
    } else if (topic == "umbriel") {
        m_umbriel = doc.object().toVariantMap();
        emit umbrielChanged();
    } else if (topic == "audio") {
        m_audio = doc.object().toVariantMap();
        emit audioChanged();
    } else if (topic == "spectrum") {
        m_spectrum = doc.array().toVariantList();
        emit spectrumChanged();
    } else if (topic == "media") {
        m_media = doc.object().toVariantMap();
        emit mediaChanged();
    } else if (topic == "backlight") {
        m_backlight = doc.object().toVariantMap();
        emit backlightChanged();
    } else if (topic == "battery") {
        m_battery = doc.object().toVariantMap();
        emit batteryChanged();
    } else if (topic == "network") {
        m_network = doc.object().toVariantMap();
        emit networkChanged();
    } else if (topic == "bluetooth") {
        m_bluetooth = doc.object().toVariantMap();
        emit bluetoothChanged();
    } else if (topic == "power") {
        m_power = doc.object().toVariantMap();
        emit powerChanged();
    } else if (topic == "notifications") {
        m_notifications = doc.object().toVariantMap();
        emit notificationsChanged();
    } else if (topic == "tray") {
        m_tray = doc.array().toVariantList();
        emit trayChanged();
    } else if (topic == "calendar") {
        m_calendar = doc.object().toVariantMap();
        emit calendarChanged();
    } else if (topic == "wallpaper") {
        m_wallpaper = doc.object().toVariantMap();
        emit wallpaperChanged();
    } else if (topic == "apps") {
        m_apps = doc.array().toVariantList();
        emit appsChanged();
    } else if (topic == "stats") {
        m_stats = doc.object().toVariantMap();
        emit statsChanged();
    } else if (topic == "updates") {
        m_updates = doc.object().toVariantMap();
        emit updatesChanged();
    } else if (topic == "sysmon") {
        m_sysmon = doc.object().toVariantMap();
        emit sysmonChanged();
    } else if (topic == "recording") {
        m_recording = doc.object().toVariantMap();
        emit recordingChanged();
    } else if (topic == "polkit") {
        m_polkit = doc.object().toVariantMap();
        emit polkitChanged();
    } else if (topic == "clipboard") {
        m_clipboard = doc.array().toVariantList();
        emit clipboardChanged();
    } else if (topic == "emoji") {
        m_emojiResults = doc.object().toVariantMap();
        emit emojiResultsChanged();
    } else if (topic == "lock") {
        m_lockState = doc.object().toVariantMap();
        emit lockStateChanged();
    } else if (topic == "plugins") {
        m_plugins = doc.object().toVariantMap();
        emit pluginsChanged();
    } else if (topic == "pluginCatalog") {
        m_pluginCatalog = doc.object().toVariantMap();
        emit pluginCatalogChanged();
    } else if (topic == "cursorCatalog") {
        m_cursorCatalog = doc.object().toVariantMap();
        emit cursorCatalogChanged();
    } else if (topic == "sounds") {
        m_sounds = doc.object().toVariantMap();
        emit soundsChanged();
    } else if (topic == "toast") {
        emit toastEvent(doc.object().toVariantMap());
    } else if (topic == "trayMenu") {
        emit trayMenuReady(doc.object().toVariantMap());
    } else if (topic == "launcherEval") {
        emit launcherEvalReady(doc.object().toVariantMap());
    } else if (topic == "fileSearch") {
        emit fileSearchReady(doc.object().toVariantMap());
    } else if (topic == "filePreview") {
        emit filePreviewReady(doc.object().toVariantMap());
    } else if (topic == "ipc") {
        const QString cmd = doc.object().value(QStringLiteral("command")).toString();
        if (cmd == QLatin1String("quit")) {
            emit aboutToQuit();
            QCoreApplication::exit(0);
        } else {
            emit ipcCommand(cmd);
        }
    } else if (topic == "pluginIpc") {
        const QJsonObject obj = doc.object();
        const QString pid = obj.value(QStringLiteral("pluginId")).toString();
        const QString cmd = obj.value(QStringLiteral("command")).toString();
        QStringList args;
        for (const QJsonValue &v : obj.value(QStringLiteral("args")).toArray()) {
            args.append(v.toString());
        }
        emit pluginIpcEvent(pid, cmd, args);
    } else if (topic == "pluginRunResult") {
        const QJsonObject obj = doc.object();
        emit pluginRunResult(
            obj.value(QStringLiteral("runId")).toString(),
            obj.value(QStringLiteral("pluginId")).toString(),
            obj.value(QStringLiteral("ok")).toBool(),
            obj.value(QStringLiteral("exitCode")).toInt(-1),
            obj.value(QStringLiteral("stdout")).toString(),
            obj.value(QStringLiteral("stderr")).toString());
    } else if (topic == "pluginHttpResult") {
        const QJsonObject obj = doc.object();
        emit pluginHttpResult(
            obj.value(QStringLiteral("reqId")).toString(),
            obj.value(QStringLiteral("pluginId")).toString(),
            obj.value(QStringLiteral("ok")).toBool(),
            obj.value(QStringLiteral("status")).toInt(0),
            obj.value(QStringLiteral("body")).toString(),
            obj.value(QStringLiteral("error")).toString());
    } else if (topic == "pluginPwResult") {
        const QJsonObject obj = doc.object();
        emit pluginPwResult(
            obj.value(QStringLiteral("reqId")).toString(),
            obj.value(QStringLiteral("pluginId")).toString(),
            obj.value(QStringLiteral("ok")).toBool(),
            obj.value(QStringLiteral("data")).toVariant(),
            obj.value(QStringLiteral("error")).toString());
    } else if (topic == "pluginPwMeter") {
        const QJsonObject obj = doc.object();
        const QString subId = obj.value(QStringLiteral("subId")).toString();
        QVariantMap data;
        data.insert(QStringLiteral("peakDb"), obj.value(QStringLiteral("peakDb")).toDouble(-120.0));
        data.insert(QStringLiteral("rmsDb"), obj.value(QStringLiteral("rmsDb")).toDouble(-120.0));
        data.insert(QStringLiteral("clipping"), obj.value(QStringLiteral("clipping")).toBool(false));
        emit pluginPwMeter(subId, data);
    } else if (topic == "clearQmlCache") {
        emit clearQmlCacheRequested();
    }
}

void ShellBridge::dispatch(const QString &action, const QVariantMap &payload)
{
    if (!m_core) {
        return;
    }
    const QByteArray actBytes = action.toUtf8();
    const QByteArray jsonBytes =
        QJsonDocument(QJsonObject::fromVariantMap(payload)).toJson(QJsonDocument::Compact);
    es_core_dispatch(m_core, actBytes.constData(), jsonBytes.constData());
}

void ShellBridge::playSound(const QString &event, double value) const
{
    if (!m_core || event.isEmpty()) {
        return;
    }
    const QByteArray evBytes = event.toUtf8();
    es_core_play_sound(m_core, evBytes.constData(), value);
}

QString ShellBridge::resolveIcon(const QString &appId) const
{
    if (!m_core || appId.isEmpty()) {
        return {};
    }
    char buf[512];
    const QByteArray idBytes = appId.toUtf8();
    if (es_core_resolve_icon(m_core, idBytes.constData(), buf, sizeof(buf)) == 0) {
        return QString::fromUtf8(buf);
    }
    return {};
}

void ShellBridge::applyIconTheme(const QString &themeName)
{
    const QString effective = themeName.isEmpty() ? m_systemIconTheme : themeName;
    if (effective == m_appliedIconTheme) {
        return;
    }
    m_appliedIconTheme = effective;

    if (themeName.isEmpty()) {
        QIcon::setThemeName(m_systemIconTheme);
        QIcon::setFallbackThemeName(m_systemFallbackIconTheme);
    } else {
        QIcon::setThemeName(themeName);
        if (themeName == QLatin1String("hicolor")) {
            QIcon::setFallbackThemeName(QStringLiteral("hicolor"));
        } else {
            QIcon::setFallbackThemeName(m_systemFallbackIconTheme);
        }
    }

    ExpressiveImageProvider::setActiveIconTheme(effective);
    ++m_iconThemeRev;
    emit iconThemeRevChanged();
}

QVariantList ShellBridge::availableIconThemes() const
{
    QStringList searchDirs = QIcon::themeSearchPaths();
    const QString home = QDir::homePath();
    const QStringList extraDirs = {
        home + QStringLiteral("/.local/share/icons"),
        home + QStringLiteral("/.icons"),
        QStringLiteral("/usr/local/share/icons"),
        QStringLiteral("/usr/share/icons"),
        QStringLiteral("/var/lib/flatpak/exports/share/icons"),
    };
    for (const QString &d : extraDirs) {
        if (!searchDirs.contains(d)) {
            searchDirs.append(d);
        }
    }

    QSet<QString> seen;
    struct ThemeEntry {
        QString id;
        QString name;
        QString comment;
    };
    QList<ThemeEntry> entries;

    for (const QString &base : searchDirs) {
        QDir baseDir(base);
        if (!baseDir.exists()) {
            continue;
        }
        const QStringList subdirs = baseDir.entryList(QDir::Dirs | QDir::NoDotAndDotDot);
        for (const QString &dirName : subdirs) {
            if (seen.contains(dirName) || dirName == QLatin1String("default")) {
                continue;
            }
            const QString indexPath = baseDir.filePath(dirName + QStringLiteral("/index.theme"));
            QFile file(indexPath);
            if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
                continue;
            }

            bool inHeader = false;
            QString displayName;
            QString comment;
            QString directories;
            QTextStream ts(&file);
            while (!ts.atEnd()) {
                const QString line = ts.readLine().trimmed();
                if (line.isEmpty() || line.startsWith(QLatin1Char('#'))) {
                    continue;
                }
                if (line.startsWith(QLatin1Char('['))) {
                    if (inHeader) {
                        break;
                    }
                    inHeader = (line == QLatin1String("[Icon Theme]"));
                    continue;
                }
                if (!inHeader) {
                    continue;
                }
                if (line.startsWith(QLatin1String("Name=")) && displayName.isEmpty()) {
                    displayName = line.mid(5).trimmed();
                } else if (line.startsWith(QLatin1String("Comment=")) && comment.isEmpty()) {
                    comment = line.mid(8).trimmed();
                } else if (line.startsWith(QLatin1String("Directories=")) && directories.isEmpty()) {
                    directories = line.mid(12).trimmed();
                }
            }

            // Skip cursor-only or stub themes without icon directories
            if (directories.isEmpty()) {
                continue;
            }
            seen.insert(dirName);
            entries.append({
                dirName,
                displayName.isEmpty() ? dirName : displayName,
                comment,
            });
        }
    }

    std::sort(entries.begin(), entries.end(), [](const ThemeEntry &a, const ThemeEntry &b) {
        if (a.id == QLatin1String("hicolor") && b.id != QLatin1String("hicolor")) return false;
        if (b.id == QLatin1String("hicolor") && a.id != QLatin1String("hicolor")) return true;
        return a.name.compare(b.name, Qt::CaseInsensitive) < 0;
    });

    QVariantList out;
    QVariantMap sysEntry;
    sysEntry.insert(QStringLiteral("id"), QString());
    sysEntry.insert(
        QStringLiteral("name"),
        m_systemIconTheme.isEmpty()
            ? QStringLiteral("System default")
            : QStringLiteral("System default (%1)").arg(m_systemIconTheme)
    );
    sysEntry.insert(QStringLiteral("comment"), QStringLiteral("Follow Qt/desktop icon theme"));
    out.append(sysEntry);

    for (const ThemeEntry &e : entries) {
        QVariantMap m;
        m.insert(QStringLiteral("id"), e.id);
        m.insert(
            QStringLiteral("name"),
            e.id == QLatin1String("hicolor")
                ? QStringLiteral("Hicolor (App originals)")
                : e.name
        );
        m.insert(QStringLiteral("comment"), e.comment);
        out.append(m);
    }
    return out;
}

QVariantList ShellBridge::availableCursorThemes() const
{
    const QString home = QDir::homePath();
    const QStringList searchDirs = {
        home + QStringLiteral("/.icons"),
        home + QStringLiteral("/.local/share/icons"),
        QStringLiteral("/usr/local/share/icons"),
        QStringLiteral("/usr/share/icons"),
    };

    QSet<QString> seen;
    struct CursorThemeEntry {
        QString id;
        QString name;
        QString comment;
    };
    QList<CursorThemeEntry> entries;

    for (const QString &base : searchDirs) {
        QDir baseDir(base);
        if (!baseDir.exists()) {
            continue;
        }
        const QStringList subdirs = baseDir.entryList(QDir::Dirs | QDir::NoDotAndDotDot);
        for (const QString &dirName : subdirs) {
            if (seen.contains(dirName) || dirName == QLatin1String("default")) {
                continue;
            }
            const QDir cursorsDir(baseDir.filePath(dirName + QStringLiteral("/cursors")));
            if (!cursorsDir.exists()) {
                continue;
            }
            if (cursorsDir.entryList(QDir::AllEntries | QDir::NoDotAndDotDot).isEmpty()) {
                continue;
            }

            QString displayName;
            QString comment;
            QFile file(baseDir.filePath(dirName + QStringLiteral("/index.theme")));
            if (file.open(QIODevice::ReadOnly | QIODevice::Text)) {
                bool inHeader = false;
                QTextStream ts(&file);
                while (!ts.atEnd()) {
                    const QString line = ts.readLine().trimmed();
                    if (line.isEmpty() || line.startsWith(QLatin1Char('#'))) {
                        continue;
                    }
                    if (line.startsWith(QLatin1Char('['))) {
                        if (inHeader) {
                            break;
                        }
                        inHeader = (line == QLatin1String("[Icon Theme]"));
                        continue;
                    }
                    if (!inHeader) {
                        continue;
                    }
                    if (line.startsWith(QLatin1String("Name=")) && displayName.isEmpty()) {
                        displayName = line.mid(5).trimmed();
                    } else if (line.startsWith(QLatin1String("Comment=")) && comment.isEmpty()) {
                        comment = line.mid(8).trimmed();
                    }
                }
            }

            seen.insert(dirName);
            entries.append({
                dirName,
                displayName.isEmpty() ? dirName : displayName,
                comment,
            });
        }
    }

    std::sort(entries.begin(), entries.end(), [](const CursorThemeEntry &a, const CursorThemeEntry &b) {
        return a.name.compare(b.name, Qt::CaseInsensitive) < 0;
    });

    QVariantList out;
    QVariantMap sysEntry;
    sysEntry.insert(QStringLiteral("id"), QString());
    sysEntry.insert(QStringLiteral("name"), QStringLiteral("System default"));
    sysEntry.insert(QStringLiteral("comment"), QStringLiteral("Use system/compositor default cursor"));
    out.append(sysEntry);

    for (const CursorThemeEntry &e : entries) {
        QVariantMap m;
        m.insert(QStringLiteral("id"), e.id);
        m.insert(QStringLiteral("name"), e.name);
        m.insert(QStringLiteral("comment"), e.comment);
        out.append(m);
    }
    return out;
}

void ShellBridge::copyToClipboard(const QString &text) const
{
    if (auto *cb = QGuiApplication::clipboard()) {
        cb->setText(text);
    }
}

static QString sanitizeScreenName(const QString &name)
{
    QString out;
    out.reserve(name.size());
    for (const QChar &ch : name) {
        if (ch.isLetterOrNumber() || ch == QLatin1Char('-') || ch == QLatin1Char('_')) {
            out.append(ch);
        } else {
            out.append(QLatin1Char('_'));
        }
    }
    return out.isEmpty() ? QStringLiteral("default") : out;
}

bool ShellBridge::captureFreeze(const QString &tmpPath)
{
    QFile::remove(tmpPath);
    const QByteArray pathBytes = tmpPath.toUtf8();
    const int rc = es_capture_screen_png(pathBytes.constData());
    if (rc != 0) {
        m_frozenFrame = QImage();
        m_virtualBounds = QRect();
        return false;
    }
    QImage img(tmpPath);
    if (img.isNull()) {
        m_frozenFrame = QImage();
        m_virtualBounds = QRect();
        return false;
    }
    m_frozenFrame = img;
    m_virtualBounds = QRect(0, 0, img.width(), img.height());
    return true;
}

bool ShellBridge::captureFreezeDesktop(const QString &basePath)
{
    const QList<QScreen *> screens = QGuiApplication::screens();
    if (screens.isEmpty()) {
        return captureFreeze(basePath + QStringLiteral(".png"));
    }

    QRect bounds;
    for (QScreen *s : screens) {
        if (!s) continue;
        bounds = bounds.isNull() ? s->geometry() : bounds.united(s->geometry());
    }
    if (bounds.isEmpty()) {
        return captureFreeze(basePath + QStringLiteral(".png"));
    }

    QImage composite(bounds.size(), QImage::Format_ARGB32_Premultiplied);
    composite.fill(Qt::black);
    QPainter painter(&composite);
    painter.setRenderHint(QPainter::SmoothPixmapTransform, true);

    bool anyOk = false;
    for (QScreen *s : screens) {
        if (!s) continue;
        const QString sName = s->name();
        const QString perPath = basePath + QLatin1Char('-') + sanitizeScreenName(sName) + QStringLiteral(".png");
        QFile::remove(perPath);
        const QByteArray pathBytes = perPath.toUtf8();
        const QByteArray nameBytes = sName.toUtf8();
        if (es_capture_output_png(pathBytes.constData(), nameBytes.constData()) == 0) {
            QImage shot(perPath);
            if (!shot.isNull()) {
                const QRect dst = s->geometry().translated(-bounds.topLeft());
                painter.drawImage(dst, shot);
                anyOk = true;
            }
        }
    }
    painter.end();

    if (!anyOk) {
        m_frozenFrame = QImage();
        m_virtualBounds = QRect();
        return false;
    }
    m_frozenFrame = composite;
    m_virtualBounds = bounds;
    return true;
}

QVariantMap ShellBridge::captureVirtualBounds() const
{
    QVariantMap m;
    m.insert(QStringLiteral("x"), m_virtualBounds.x());
    m.insert(QStringLiteral("y"), m_virtualBounds.y());
    m.insert(QStringLiteral("width"), m_virtualBounds.width());
    m.insert(QStringLiteral("height"), m_virtualBounds.height());
    return m;
}

static void paintAnnotationsOnImage(QImage &img, const QVariantList &annotations, const QRect &cropRect, double sx, double sy)
{
    if (annotations.isEmpty()) {
        return;
    }
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing, true);
    p.setRenderHint(QPainter::TextAntialiasing, true);
    p.translate(-cropRect.x(), -cropRect.y());

    for (const QVariant &item : annotations) {
        const QVariantMap s = item.toMap();
        const QString tool = s.value(QStringLiteral("tool")).toString();
        QColor col(s.value(QStringLiteral("color"), QStringLiteral("#FF4D4F")).toString());
        if (tool == QLatin1String("highlighter")) {
            col.setAlphaF(0.42);
        }
        const double w = s.value(QStringLiteral("width"), 4.0).toDouble() * ((sx + sy) * 0.5);
        QPen pen(col, qMax(1.0, w), Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
        p.setPen(pen);
        p.setBrush(Qt::NoBrush);

        if (tool == QLatin1String("pen") || tool == QLatin1String("highlighter")) {
            const QVariantList pts = s.value(QStringLiteral("points")).toList();
            if (pts.size() == 1) {
                const QVariantList pt = pts[0].toList();
                if (pt.size() == 2) {
                    p.setBrush(col);
                    p.setPen(Qt::NoPen);
                    p.drawEllipse(QPointF(pt[0].toDouble() * sx, pt[1].toDouble() * sy), w * 0.5, w * 0.5);
                }
            } else if (pts.size() >= 2) {
                QPainterPath path;
                const QVariantList p0 = pts[0].toList();
                if (p0.size() == 2) {
                    path.moveTo(p0[0].toDouble() * sx, p0[1].toDouble() * sy);
                    for (int i = 1; i < pts.size(); ++i) {
                        const QVariantList pi = pts[i].toList();
                        if (pi.size() == 2) {
                            path.lineTo(pi[0].toDouble() * sx, pi[1].toDouble() * sy);
                        }
                    }
                    p.drawPath(path);
                }
            }
        } else if (tool == QLatin1String("line")) {
            p.drawLine(
                QPointF(s.value(QStringLiteral("x1")).toDouble() * sx, s.value(QStringLiteral("y1")).toDouble() * sy),
                QPointF(s.value(QStringLiteral("x2")).toDouble() * sx, s.value(QStringLiteral("y2")).toDouble() * sy)
            );
        } else if (tool == QLatin1String("arrow")) {
            const double x1 = s.value(QStringLiteral("x1")).toDouble() * sx;
            const double y1 = s.value(QStringLiteral("y1")).toDouble() * sy;
            const double x2 = s.value(QStringLiteral("x2")).toDouble() * sx;
            const double y2 = s.value(QStringLiteral("y2")).toDouble() * sy;
            const double angle = std::atan2(y2 - y1, x2 - x1);
            const double headLen = qMax(14.0 * ((sx + sy) * 0.5), w * 3.0);
            p.drawLine(QPointF(x1, y1), QPointF(x2, y2));
            p.drawLine(
                QPointF(x2 - headLen * std::cos(angle - M_PI / 5.2), y2 - headLen * std::sin(angle - M_PI / 5.2)),
                QPointF(x2, y2)
            );
            p.drawLine(
                QPointF(x2 - headLen * std::cos(angle + M_PI / 5.2), y2 - headLen * std::sin(angle + M_PI / 5.2)),
                QPointF(x2, y2)
            );
        } else if (tool == QLatin1String("rect")) {
            const double x1 = s.value(QStringLiteral("x1")).toDouble() * sx;
            const double y1 = s.value(QStringLiteral("y1")).toDouble() * sy;
            const double x2 = s.value(QStringLiteral("x2")).toDouble() * sx;
            const double y2 = s.value(QStringLiteral("y2")).toDouble() * sy;
            p.drawRect(QRectF(QPointF(qMin(x1, x2), qMin(y1, y2)), QPointF(qMax(x1, x2), qMax(y1, y2))));
        } else if (tool == QLatin1String("ellipse")) {
            const double x1 = s.value(QStringLiteral("x1")).toDouble() * sx;
            const double y1 = s.value(QStringLiteral("y1")).toDouble() * sy;
            const double x2 = s.value(QStringLiteral("x2")).toDouble() * sx;
            const double y2 = s.value(QStringLiteral("y2")).toDouble() * sy;
            p.drawEllipse(QRectF(QPointF(qMin(x1, x2), qMin(y1, y2)), QPointF(qMax(x1, x2), qMax(y1, y2))));
        } else if (tool == QLatin1String("text")) {
            const double sz = s.value(QStringLiteral("size"), 24.0).toDouble() * ((sx + sy) * 0.5);
            QFont f(QStringLiteral("sans-serif"));
            f.setPixelSize(qMax(10, static_cast<int>(std::round(sz))));
            f.setBold(true);
            p.setFont(f);
            p.setPen(col);
            p.drawText(
                QPointF(s.value(QStringLiteral("x")).toDouble() * sx, s.value(QStringLiteral("y")).toDouble() * sy + sz),
                s.value(QStringLiteral("text")).toString()
            );
        } else if (tool == QLatin1String("number")) {
            const double rad = s.value(QStringLiteral("radius"), 14.0).toDouble() * ((sx + sy) * 0.5);
            const QPointF c(s.value(QStringLiteral("x")).toDouble() * sx, s.value(QStringLiteral("y")).toDouble() * sy);
            p.setPen(Qt::NoPen);
            p.setBrush(col);
            p.drawEllipse(c, rad, rad);
            const double luma = 0.299 * col.redF() + 0.587 * col.greenF() + 0.114 * col.blueF();
            p.setPen(luma > 0.58 ? QColor(QStringLiteral("#111827")) : Qt::white);
            QFont f(QStringLiteral("sans-serif"));
            f.setPixelSize(qMax(10, static_cast<int>(std::round(rad * 1.15))));
            f.setBold(true);
            p.setFont(f);
            p.drawText(QRectF(c.x() - rad, c.y() - rad, rad * 2, rad * 2), Qt::AlignCenter, QString::number(s.value(QStringLiteral("num"), 1).toInt()));
        }
    }
}

QString ShellBridge::saveCapturedRegion(
    int x,
    int y,
    int w,
    int h,
    int viewW,
    int viewH,
    const QString &dir,
    const QString &format,
    bool copyClip,
    const QVariantList &annotations
)
{
    if (m_frozenFrame.isNull() || viewW <= 0 || viewH <= 0 || w <= 0 || h <= 0) {
        return {};
    }
    const double sx = static_cast<double>(m_frozenFrame.width()) / viewW;
    const double sy = static_cast<double>(m_frozenFrame.height()) / viewH;
    QRect cropRect(
        static_cast<int>(std::round(x * sx)),
        static_cast<int>(std::round(y * sy)),
        static_cast<int>(std::round(w * sx)),
        static_cast<int>(std::round(h * sy))
    );
    cropRect = cropRect.intersected(m_frozenFrame.rect());
    if (cropRect.isEmpty()) {
        return {};
    }

    QImage cropped = m_frozenFrame.copy(cropRect);
    paintAnnotationsOnImage(cropped, annotations, cropRect, sx, sy);

    if (copyClip) {
        if (auto *cb = QGuiApplication::clipboard()) {
            cb->setImage(cropped);
        }
    }

    QString outPath;
    if (!dir.isEmpty()) {
        QString expanded = dir;
        if (expanded.startsWith(QLatin1String("~/"))) {
            expanded = QDir::homePath() + expanded.mid(1);
        }
        QDir().mkpath(expanded);
        const QString fmt = (format == QLatin1String("jpg") || format == QLatin1String("webp"))
            ? format
            : QStringLiteral("png");
        const QString stamp = QDateTime::currentDateTime().toString(QStringLiteral("yyyy-MM-dd_HH-mm-ss"));
        outPath = expanded + QStringLiteral("/screenshot-") + stamp + QLatin1Char('.') + fmt;
        cropped.save(outPath, fmt.toUpper().toLatin1().constData());
    }

    m_frozenFrame = QImage();
    return outPath;
}

QVariantMap ShellBridge::samplePixelInfo(int x, int y, int viewW, int viewH, int radius) const
{
    QVariantMap out;
    if (m_frozenFrame.isNull() || viewW <= 0 || viewH <= 0) {
        return out;
    }
    const int r = qBound(1, radius, 8);
    const int cx = qBound(0, static_cast<int>(std::round(x * static_cast<double>(m_frozenFrame.width()) / viewW)), m_frozenFrame.width() - 1);
    const int cy = qBound(0, static_cast<int>(std::round(y * static_cast<double>(m_frozenFrame.height()) / viewH)), m_frozenFrame.height() - 1);
    const QColor c = m_frozenFrame.pixelColor(cx, cy);
    const QString hex = QStringLiteral("#%1%2%3")
        .arg(c.red(), 2, 16, QLatin1Char('0'))
        .arg(c.green(), 2, 16, QLatin1Char('0'))
        .arg(c.blue(), 2, 16, QLatin1Char('0'))
        .toUpper();

    QVariantList grid;
    grid.reserve((2 * r + 1) * (2 * r + 1));
    for (int dy = -r; dy <= r; ++dy) {
        for (int dx = -r; dx <= r; ++dx) {
            const int px = qBound(0, cx + dx, m_frozenFrame.width() - 1);
            const int py = qBound(0, cy + dy, m_frozenFrame.height() - 1);
            const QColor pc = m_frozenFrame.pixelColor(px, py);
            grid.append(pc.name());
        }
    }

    out.insert(QStringLiteral("hex"), hex);
    out.insert(QStringLiteral("r"), c.red());
    out.insert(QStringLiteral("g"), c.green());
    out.insert(QStringLiteral("b"), c.blue());
    out.insert(QStringLiteral("size"), 2 * r + 1);
    out.insert(QStringLiteral("grid"), grid);
    return out;
}

QString ShellBridge::samplePixelHex(int x, int y, int viewW, int viewH) const
{
    if (m_frozenFrame.isNull() || viewW <= 0 || viewH <= 0) {
        return QStringLiteral("#000000");
    }
    const int px = qBound(0, static_cast<int>(std::round(x * static_cast<double>(m_frozenFrame.width()) / viewW)), m_frozenFrame.width() - 1);
    const int py = qBound(0, static_cast<int>(std::round(y * static_cast<double>(m_frozenFrame.height()) / viewH)), m_frozenFrame.height() - 1);
    const QColor c = m_frozenFrame.pixelColor(px, py);
    return QStringLiteral("#%1%2%3")
        .arg(c.red(), 2, 16, QLatin1Char('0'))
        .arg(c.green(), 2, 16, QLatin1Char('0'))
        .arg(c.blue(), 2, 16, QLatin1Char('0'))
        .toUpper();
}

void ShellBridge::clearFrozenFrame()
{
    m_frozenFrame = QImage();
    m_virtualBounds = QRect();
}

void ShellBridge::clearQmlCache()
{
    emit clearQmlCacheRequested();
}

void ShellBridge::runCommand(const QString &command)
{
    emit ipcCommand(command);
}

void ShellBridge::trimHeap() const
{
#ifdef __linux__
    malloc_trim(0);
#endif
}

void ShellBridge::restartShell() const
{
    const QString appPath = QCoreApplication::applicationFilePath();
    QStringList appArgs;
    appArgs << QStringLiteral("--replace");
    if (m_sideBySide) {
        appArgs << QStringLiteral("--side-by-side");
    }

#ifdef __linux__
    // When expd runs inside a systemd --user unit (including systemd-run),
    // a plain detached child stays in the same cgroup and gets killed by
    // systemd (KillMode=control-group) as soon as the old main PID exits.
    // Launching via systemd-run places the replacement in its own transient unit.
    const QString systemdRun = QStandardPaths::findExecutable(QStringLiteral("systemd-run"));
    if (!systemdRun.isEmpty()) {
        QStringList runArgs;
        runArgs << QStringLiteral("--user")
                << QStringLiteral("--collect")
                << QStringLiteral("--quiet");
        static const char *kForwardEnv[] = {
            "WAYLAND_DISPLAY",
            "DISPLAY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "XDG_CURRENT_DESKTOP",
            "XDG_SESSION_DESKTOP",
            "UMBRIEL_SOCKET",
            "LABWC_PID",
            "SWAYSOCK",
            "HYPRLAND_INSTANCE_SIGNATURE",
            "EXPRESSIVE_QML_DIR",
        };
        for (const char *key : kForwardEnv) {
            const QString val = qEnvironmentVariable(key);
            if (!val.isEmpty()) {
                runArgs << QStringLiteral("--setenv=%1=%2").arg(QString::fromLatin1(key), val);
            }
        }
        runArgs << QStringLiteral("--") << appPath << appArgs;
        if (QProcess::execute(systemdRun, runArgs) == 0) {
            return;
        }
    }
#endif

    QProcess::startDetached(appPath, appArgs);
}

void ShellBridge::quit() const
{
    QCoreApplication::exit(0);
}
