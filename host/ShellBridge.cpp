#include "ShellBridge.h"

#include <QClipboard>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMetaObject>
#include <QThread>

#ifdef __linux__
#include <malloc.h>
#endif

ShellBridge::ShellBridge(bool sideBySide, QObject *parent)
    : QObject(parent)
    , m_sideBySide(sideBySide)
{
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
        emit configChanged();
    } else if (topic == "deps") {
        m_deps = doc.object().toVariantMap();
        emit depsChanged();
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
    } else if (topic == "sysmon") {
        m_sysmon = doc.object().toVariantMap();
        emit sysmonChanged();
    } else if (topic == "toast") {
        emit toastEvent(doc.object().toVariantMap());
    } else if (topic == "trayMenu") {
        emit trayMenuReady(doc.object().toVariantMap());
    } else if (topic == "launcherEval") {
        emit launcherEvalReady(doc.object().toVariantMap());
    } else if (topic == "ipc") {
        const QString cmd = doc.object().value(QStringLiteral("command")).toString();
        if (cmd == QLatin1String("quit")) {
            QGuiApplication::quit();
        } else {
            emit ipcCommand(cmd);
        }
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

void ShellBridge::copyToClipboard(const QString &text) const
{
    if (auto *cb = QGuiApplication::clipboard()) {
        cb->setText(text);
    }
}

void ShellBridge::trimHeap() const
{
#ifdef __linux__
    malloc_trim(0);
#endif
}

void ShellBridge::quit() const
{
    QGuiApplication::quit();
}
