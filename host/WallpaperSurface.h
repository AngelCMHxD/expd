#pragma once

#include <QImage>
#include <QQuickItem>
#include <QSize>
#include <QString>
#include <QUrl>

#include <memory>

class WallpaperSource;

// Hardware-accelerated QQuickItem backed by a shared, ref-counted off-thread QImageReader decoder.
// - Decodes each static/animated wallpaper ONCE across all monitors (zero duplicate CPU/RAM work).
// - Advances animated GIF/WebP frames on a dedicated worker thread (zero GUI thread stalls).
// - Retains only the single current frame QImage in RAM (no multi-frame cache bloat).
class WallpaperSurface : public QQuickItem
{
    Q_OBJECT
    Q_PROPERTY(QString source READ source WRITE setSource NOTIFY sourceChanged)
    Q_PROPERTY(bool playing READ playing WRITE setPlaying NOTIFY playingChanged)
    Q_PROPERTY(bool smooth READ smooth WRITE setSmooth NOTIFY smoothChanged)
    Q_PROPERTY(QSize targetSize READ targetSize WRITE setTargetSize NOTIFY targetSizeChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY readyChanged)
    Q_PROPERTY(bool animated READ animated NOTIFY animatedChanged)

public:
    explicit WallpaperSurface(QQuickItem *parent = nullptr);
    ~WallpaperSurface() override;

    QString source() const { return m_source; }
    void setSource(const QString &source);

    bool playing() const { return m_playing; }
    void setPlaying(bool playing);

    bool smooth() const { return m_smooth; }
    void setSmooth(bool smooth);

    QSize targetSize() const { return m_targetSize; }
    void setTargetSize(const QSize &size);

    bool ready() const { return m_ready; }
    bool animated() const { return m_animated; }

signals:
    void sourceChanged();
    void playingChanged();
    void smoothChanged();
    void targetSizeChanged();
    void readyChanged();
    void animatedChanged();
    void frameReady();

protected:
    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *data) override;
    void releaseResources() override;

private:
    friend class WallpaperSource;
    void attachSource();
    void detachSource();
    void onSourceFrameUpdated(quint64 seq);
    void onSourceMetaChanged(bool animated);

    QString m_source;
    bool m_playing = true;
    bool m_smooth = true;
    QSize m_targetSize;
    bool m_ready = false;
    bool m_animated = false;
    bool m_consumerRegistered = false;

    std::shared_ptr<WallpaperSource> m_shared;
    quint64 m_uploadedSeq = 0;
    QImage m_lastFrame;
    bool m_forceTextureUpload = false;
    bool m_lastSmooth = true;
};
