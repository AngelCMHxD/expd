#pragma once

#include "expressive_ffi.h"

#include <QImage>
#include <QObject>
#include <QString>
#include <QVariantList>
#include <QVariantMap>

class ShellBridge : public QObject
{
    Q_OBJECT

    Q_PROPERTY(bool sideBySide READ sideBySide CONSTANT)
    Q_PROPERTY(QVariantMap palette READ palette NOTIFY paletteChanged)
    Q_PROPERTY(QVariantMap config READ config NOTIFY configChanged)
    Q_PROPERTY(QVariantMap deps READ deps NOTIFY depsChanged)
    Q_PROPERTY(QVariantMap templates READ templates NOTIFY templatesChanged)
    Q_PROPERTY(QVariantMap compositor READ compositor NOTIFY compositorChanged)
    Q_PROPERTY(QVariantMap displays READ displays NOTIFY displaysChanged)
    Q_PROPERTY(QVariantMap nightLight READ nightLight NOTIFY nightLightChanged)
    Q_PROPERTY(QVariantMap umbriel READ umbriel NOTIFY umbrielChanged)
    Q_PROPERTY(QVariantMap audio READ audio NOTIFY audioChanged)
    Q_PROPERTY(QVariantList spectrum READ spectrum NOTIFY spectrumChanged)
    Q_PROPERTY(QVariantMap media READ media NOTIFY mediaChanged)
    Q_PROPERTY(QVariantMap backlight READ backlight NOTIFY backlightChanged)
    Q_PROPERTY(QVariantMap battery READ battery NOTIFY batteryChanged)
    Q_PROPERTY(QVariantMap network READ network NOTIFY networkChanged)
    Q_PROPERTY(QVariantMap bluetooth READ bluetooth NOTIFY bluetoothChanged)
    Q_PROPERTY(QVariantMap power READ power NOTIFY powerChanged)
    Q_PROPERTY(QVariantMap notifications READ notifications NOTIFY notificationsChanged)
    Q_PROPERTY(QVariantList tray READ tray NOTIFY trayChanged)
    Q_PROPERTY(QVariantMap calendar READ calendar NOTIFY calendarChanged)
    Q_PROPERTY(QVariantMap wallpaper READ wallpaper NOTIFY wallpaperChanged)
    Q_PROPERTY(QVariantList apps READ apps NOTIFY appsChanged)
    Q_PROPERTY(QVariantMap stats READ stats NOTIFY statsChanged)
    Q_PROPERTY(QVariantMap updates READ updates NOTIFY updatesChanged)
    Q_PROPERTY(QVariantMap sysmon READ sysmon NOTIFY sysmonChanged)
    Q_PROPERTY(QVariantMap recording READ recording NOTIFY recordingChanged)
    Q_PROPERTY(QVariantMap polkit READ polkit NOTIFY polkitChanged)
    Q_PROPERTY(QVariantList clipboard READ clipboard NOTIFY clipboardChanged)
    Q_PROPERTY(QVariantMap emojiResults READ emojiResults NOTIFY emojiResultsChanged)
    Q_PROPERTY(QVariantMap lockState READ lockState NOTIFY lockStateChanged)
    Q_PROPERTY(QVariantMap plugins READ plugins NOTIFY pluginsChanged)
    Q_PROPERTY(QVariantMap pluginCatalog READ pluginCatalog NOTIFY pluginCatalogChanged)
    Q_PROPERTY(QVariantMap cursorCatalog READ cursorCatalog NOTIFY cursorCatalogChanged)
    Q_PROPERTY(QVariantMap sounds READ sounds NOTIFY soundsChanged)
    Q_PROPERTY(int iconThemeRev READ iconThemeRev NOTIFY iconThemeRevChanged)
    Q_PROPERTY(QString systemIconTheme READ systemIconTheme CONSTANT)
    Q_PROPERTY(QString reopenSettingsTab READ reopenSettingsTab CONSTANT)

public:
    explicit ShellBridge(bool sideBySide, bool replace = false, QObject *parent = nullptr);
    ~ShellBridge() override;

    void start();
    EsCore *rawCore() const { return m_core; }

    void noteLayerPointerEnter(const void *win, const QString &screenName);
    void noteLayerPointerMotion(const void *win, const QString &screenName, double movedPx);
    void noteLayerPointerClick(const void *win, const QString &screenName);
    void noteLayerPointerLeave(const void *win, const QString &predictedScreenName);
    void noteLayerDestroyed(const void *win);

    bool sideBySide() const { return m_sideBySide; }
    QVariantMap palette() const { return m_palette; }
    QVariantMap config() const { return m_config; }
    QVariantMap deps() const { return m_deps; }
    QVariantMap templates() const { return m_templates; }
    QVariantMap compositor() const { return m_compositor; }
    QVariantMap displays() const { return m_displays; }
    QVariantMap nightLight() const { return m_nightLight; }
    QVariantMap umbriel() const { return m_umbriel; }
    QVariantMap audio() const { return m_audio; }
    QVariantList spectrum() const { return m_spectrum; }
    QVariantMap media() const { return m_media; }
    QVariantMap backlight() const { return m_backlight; }
    QVariantMap battery() const { return m_battery; }
    QVariantMap network() const { return m_network; }
    QVariantMap bluetooth() const { return m_bluetooth; }
    QVariantMap power() const { return m_power; }
    QVariantMap notifications() const { return m_notifications; }
    QVariantList tray() const { return m_tray; }
    QVariantMap calendar() const { return m_calendar; }
    QVariantMap wallpaper() const { return m_wallpaper; }
    QVariantList apps() const { return m_apps; }
    QVariantMap stats() const { return m_stats; }
    QVariantMap updates() const { return m_updates; }
    QVariantMap sysmon() const { return m_sysmon; }
    QVariantMap recording() const { return m_recording; }
    QVariantMap polkit() const { return m_polkit; }
    QVariantList clipboard() const { return m_clipboard; }
    QVariantMap emojiResults() const { return m_emojiResults; }
    QVariantMap lockState() const { return m_lockState; }
    QVariantMap plugins() const { return m_plugins; }
    QVariantMap pluginCatalog() const { return m_pluginCatalog; }
    QVariantMap cursorCatalog() const { return m_cursorCatalog; }
    QVariantMap sounds() const { return m_sounds; }
    int iconThemeRev() const { return m_iconThemeRev; }
    QString systemIconTheme() const { return m_systemIconTheme; }
    QString reopenSettingsTab() const { return m_reopenSettingsTab; }

    Q_INVOKABLE QString lastSettingsTab() const;
    Q_INVOKABLE void saveLastSettingsTab(const QString &tab);
    Q_INVOKABLE void markReopenSettingsOnReplace(const QString &tab) const;
    Q_INVOKABLE void dispatch(const QString &action, const QVariantMap &payload = {});
    Q_INVOKABLE void playSound(const QString &event, double value = 0.0) const;
    Q_INVOKABLE QString resolveIcon(const QString &appId) const;
    Q_INVOKABLE QVariantList availableIconThemes() const;
    Q_INVOKABLE QVariantList availableCursorThemes() const;
    Q_INVOKABLE void copyToClipboard(const QString &text) const;
    Q_INVOKABLE bool captureFreeze(const QString &tmpPath);
    Q_INVOKABLE bool captureFreezeDesktop(const QString &basePath);
    Q_INVOKABLE QVariantMap captureVirtualBounds() const;
    Q_INVOKABLE QString saveCapturedRegion(int x, int y, int w, int h, int viewW, int viewH, const QString &dir, const QString &format, bool copyClip, const QVariantList &annotations = {});
    Q_INVOKABLE QString samplePixelHex(int x, int y, int viewW, int viewH) const;
    Q_INVOKABLE QVariantMap samplePixelInfo(int x, int y, int viewW, int viewH, int radius = 5) const;
    Q_INVOKABLE void resetPointerMotionBudget();
    Q_INVOKABLE void clearFrozenFrame();
    Q_INVOKABLE void trimHeap() const;
    Q_INVOKABLE void clearQmlCache();
    Q_INVOKABLE void runCommand(const QString &command);
    Q_INVOKABLE void restartShell() const;
    Q_INVOKABLE void quit() const;

signals:
    void paletteChanged();
    void configChanged();
    void depsChanged();
    void templatesChanged();
    void compositorChanged();
    void displaysChanged();
    void nightLightChanged();
    void umbrielChanged();
    void audioChanged();
    void spectrumChanged();
    void mediaChanged();
    void backlightChanged();
    void batteryChanged();
    void networkChanged();
    void bluetoothChanged();
    void powerChanged();
    void notificationsChanged();
    void trayChanged();
    void calendarChanged();
    void wallpaperChanged();
    void appsChanged();
    void statsChanged();
    void updatesChanged();
    void sysmonChanged();
    void recordingChanged();
    void polkitChanged();
    void clipboardChanged();
    void emojiResultsChanged();
    void lockStateChanged();
    void pluginsChanged();
    void pluginCatalogChanged();
    void cursorCatalogChanged();
    void soundsChanged();
    void iconThemeRevChanged();

    void ipcCommand(const QString &command);
    void pluginIpcEvent(const QString &pluginId, const QString &command, const QStringList &args);
    void pluginRunResult(const QString &runId, const QString &pluginId, bool ok, int exitCode, const QString &stdoutText, const QString &stderrText);
    void pluginHttpResult(const QString &reqId, const QString &pluginId, bool ok, int status, const QString &body, const QString &error);
    void pluginPwResult(const QString &reqId, const QString &pluginId, bool ok, const QVariant &data, const QString &error);
    void pluginPwMeter(const QString &subId, const QVariantMap &data);
    void clearQmlCacheRequested();
    void toastEvent(const QVariantMap &event);
    void trayMenuReady(const QVariantMap &menu);
    void launcherEvalReady(const QVariantMap &payload);
    void fileSearchReady(const QVariantMap &payload);
    void filePreviewReady(const QVariantMap &payload);
    void pointerScreenActivated(const QString &screenName);
    void aboutToQuit();

private:
    static void rustCallback(
        void *userData,
        const char *topicPtr,
        size_t topicLen,
        const char *jsonPtr,
        size_t jsonLen
    );

    void handleEventOnMain(const QByteArray &topic, const QByteArray &jsonBytes);
    void applyIconTheme(const QString &themeName);

    bool m_sideBySide = false;
    EsCore *m_core = nullptr;
    QString m_systemIconTheme;
    QString m_systemFallbackIconTheme;
    QString m_appliedIconTheme;
    QString m_lastSettingsTab;
    QString m_reopenSettingsTab;
    int m_iconThemeRev = 0;

    QVariantMap m_palette;
    QVariantMap m_config;
    QVariantMap m_deps;
    QVariantMap m_templates;
    QVariantMap m_compositor;
    QVariantMap m_displays;
    QVariantMap m_nightLight;
    QVariantMap m_umbriel;
    QVariantMap m_audio;
    QVariantList m_spectrum;
    QVariantMap m_media;
    QVariantMap m_backlight;
    QVariantMap m_battery;
    QVariantMap m_network;
    QVariantMap m_bluetooth;
    QVariantMap m_power;
    QVariantMap m_notifications;
    QVariantList m_tray;
    QVariantMap m_calendar;
    QVariantMap m_wallpaper;
    QVariantList m_apps;
    QVariantMap m_stats;
    QVariantMap m_updates;
    QVariantMap m_sysmon;
    QVariantMap m_recording;
    QVariantMap m_polkit;
    QVariantList m_clipboard;
    QVariantMap m_emojiResults;
    QVariantMap m_lockState;
    QVariantMap m_plugins;
    QVariantMap m_pluginCatalog;
    QVariantMap m_cursorCatalog;
    QVariantMap m_sounds;
    QImage m_frozenFrame;
    QRect m_virtualBounds;

    QString m_lastPointerScreen;
    bool m_needMotionToReclaim = false;
    double m_motionSinceReset = 0.0;
};
