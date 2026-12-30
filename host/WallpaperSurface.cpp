#include "WallpaperSurface.h"
#include "VideoDecode.h"

#include <QCoreApplication>
#include <QElapsedTimer>
#include <QFileInfo>
#include <QGuiApplication>
#include <QHash>
#include <QImageReader>
#include <QPointer>
#include <QQuickWindow>
#include <QScreen>
#include <QSGSimpleTextureNode>
#include <QSGTexture>
#include <QUrl>
#include <rhi/qrhi.h>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <condition_variable>
#include <mutex>
#include <set>
#include <thread>
#include <vector>

#ifdef __linux__
#include <malloc.h>
#endif

namespace {

std::mutex g_workerCountMu;
std::condition_variable g_workerCountCv;
int g_activeWorkers = 0;
std::atomic<bool> g_shuttingDown{false};
std::once_flag g_postRoutineOnce;

struct WorkerGuard {
    WorkerGuard() = default;
    ~WorkerGuard()
    {
        std::lock_guard<std::mutex> lock(g_workerCountMu);
        if (--g_activeWorkers <= 0) {
            g_workerCountCv.notify_all();
        }
    }
};

void incrementActiveWorkers()
{
    std::lock_guard<std::mutex> lock(g_workerCountMu);
    ++g_activeWorkers;
}

void waitForAllWorkersOnShutdown();

void ensurePostRoutineRegistered()
{
    std::call_once(g_postRoutineOnce, []() {
        qAddPostRoutine(waitForAllWorkersOnShutdown);
    });
}

QString normalizeLocalPath(const QString &src)
{
    if (src.isEmpty()) {
        return {};
    }
    if (src.startsWith(QLatin1String("file://"))) {
        return QUrl(src).toLocalFile();
    }
    return src;
}

QSize computeDefaultMaxScreenSize()
{
    QSize best(1920, 1080);
    const auto screens = QGuiApplication::screens();
    if (!screens.isEmpty()) {
        best = QSize(1, 1);
        for (const QScreen *s : screens) {
            if (!s) continue;
            const qreal dpr = std::max<qreal>(1.0, s->devicePixelRatio());
            const QSize px(
                std::max(1, static_cast<int>(std::lround(s->size().width() * dpr))),
                std::max(1, static_cast<int>(std::lround(s->size().height() * dpr)))
            );
            best.setWidth(std::max(best.width(), px.width()));
            best.setHeight(std::max(best.height(), px.height()));
        }
    }
    return best;
}

int clampedDelayMs(int rawDelay)
{
    // Match browser/Qt convention: 0 or sub-16ms GIF/WebP delays default to 100ms.
    if (rawDelay < 16) {
        return 100;
    }
    return std::min(rawDelay, 5000);
}

QSize coverScaledSize(const QSize &orig, const QSize &maxBox)
{
    if (!orig.isValid() || orig.width() <= 0 || orig.height() <= 0) {
        return {};
    }
    if (!maxBox.isValid() || maxBox.width() <= 0 || maxBox.height() <= 0) {
        return orig;
    }
    // Never upscale small images/pixel-art GIFs.
    if (orig.width() <= maxBox.width() && orig.height() <= maxBox.height()) {
        return orig;
    }
    return orig.scaled(maxBox, Qt::KeepAspectRatioByExpanding);
}

QImage ensureGpuReadyFormat(QImage img)
{
    if (img.isNull()) {
        return img;
    }
    const QImage::Format fmt = img.format();
    if (fmt == QImage::Format_RGB32 || fmt == QImage::Format_ARGB32_Premultiplied) {
        return img;
    }
    return img.convertToFormat(
        img.hasAlphaChannel() ? QImage::Format_ARGB32_Premultiplied : QImage::Format_RGB32
    );
}

QString cacheKeyFor(const QString &path, const QSize &target)
{
    return path + QLatin1Char('#') + QString::number(target.width()) + QLatin1Char('x')
        + QString::number(target.height());
}

QRectF computeCoverSourceRect(const QSize &imgSize, const QRectF &destRect)
{
    if (!imgSize.isValid() || imgSize.width() <= 0 || imgSize.height() <= 0
        || destRect.width() <= 0.0 || destRect.height() <= 0.0)
    {
        return QRectF(0, 0, imgSize.width(), imgSize.height());
    }
    const qreal imgAspect = static_cast<qreal>(imgSize.width()) / imgSize.height();
    const qreal dstAspect = destRect.width() / destRect.height();
    if (imgAspect > dstAspect) {
        const qreal srcW = imgSize.height() * dstAspect;
        const qreal srcX = (imgSize.width() - srcW) * 0.5;
        return QRectF(srcX, 0.0, srcW, imgSize.height());
    }
    const qreal srcH = imgSize.width() / dstAspect;
    const qreal srcY = (imgSize.height() - srcH) * 0.5;
    return QRectF(0.0, srcY, imgSize.width(), srcH);
}

} // namespace

// Shared background decoder for a single (path, targetSize) wallpaper.
// Holds at most ONE decoded QImage in RAM and notifies all attached WallpaperSurface items.
class WallpaperSource : public std::enable_shared_from_this<WallpaperSource>
{
public:
    WallpaperSource(QString key, QString path, QSize targetSize)
        : m_key(std::move(key))
        , m_path(std::move(path))
        , m_targetSize(targetSize)
    {
    }

    ~WallpaperSource()
    {
        stopAsync();
    }

    void start()
    {
        std::lock_guard<std::mutex> lock(m_mu);
        if (m_started || m_stop) {
            return;
        }
        m_started = true;
        incrementActiveWorkers();
        auto self = shared_from_this();
        m_worker = std::thread([self]() { self->runLoop(); });
    }

    bool isStopping() const
    {
        std::lock_guard<std::mutex> lock(m_mu);
        return m_stop;
    }

    void stopAsync()
    {
        std::thread toDetach;
        {
            std::lock_guard<std::mutex> lock(m_mu);
            if (m_stop) {
                return;
            }
            m_stop = true;
            m_cv.notify_all();
            if (m_worker.joinable()) {
                toDetach = std::move(m_worker);
            }
        }
        if (toDetach.joinable()) {
            toDetach.detach();
        }
    }

    QString key() const { return m_key; }

    bool addConsumer(WallpaperSurface *item, bool playing)
    {
        std::lock_guard<std::mutex> lock(m_mu);
        if (m_stop) {
            return false;
        }
        m_consumers.insert(item);
        if (playing) {
            m_playingConsumers.insert(item);
        } else {
            m_playingConsumers.erase(item);
        }
        m_cv.notify_all();
        return true;
    }

    void setConsumerPlaying(WallpaperSurface *item, bool playing)
    {
        std::lock_guard<std::mutex> lock(m_mu);
        if (m_consumers.find(item) == m_consumers.end()) {
            return;
        }
        if (playing) {
            m_playingConsumers.insert(item);
        } else {
            m_playingConsumers.erase(item);
        }
        m_cv.notify_all();
    }

    // Returns true when no consumers remain so the caller can stop the worker asynchronously.
    bool removeConsumer(WallpaperSurface *item)
    {
        std::lock_guard<std::mutex> lock(m_mu);
        m_consumers.erase(item);
        m_playingConsumers.erase(item);
        m_cv.notify_all();
        return m_consumers.empty();
    }

    std::pair<QImage, quint64> latestFrame() const
    {
        std::lock_guard<std::mutex> lock(m_mu);
        return {m_frame, m_seq};
    }

    bool isAnimated() const
    {
        std::lock_guard<std::mutex> lock(m_mu);
        return m_animated;
    }

    bool isReady() const
    {
        std::lock_guard<std::mutex> lock(m_mu);
        return m_seq > 0 && !m_frame.isNull();
    }

private:
    bool openReader(QImageReader &reader, bool &outAnimated, QSize &outScaled) const
    {
        reader.setFileName(m_path);
        reader.setAutoTransform(true);
        const QSize orig = reader.size();
        outAnimated = reader.supportsAnimation() && reader.imageCount() != 1;
        outScaled = coverScaledSize(orig, m_targetSize);
        if (outScaled.isValid() && orig.isValid() && outScaled != orig) {
            reader.setScaledSize(outScaled);
        }
        return true;
    }

    void publishFrame(QImage img, bool animated, bool notifyMeta)
    {
        if (g_shuttingDown.load(std::memory_order_acquire) || QCoreApplication::closingDown()) {
            return;
        }
        QImage readyImg = ensureGpuReadyFormat(std::move(img));
        quint64 seq = 0;
        std::vector<QPointer<WallpaperSurface>> targets;
        {
            std::lock_guard<std::mutex> lock(m_mu);
            m_frame = std::move(readyImg);
            m_animated = animated;
            seq = ++m_seq;
            // On subsequent video/animated frames, only notify actively playing consumers so
            // fullscreen-occluded or locked monitors stop uploading GPU textures.
            const auto &recipients = (notifyMeta || m_playingConsumers.empty())
                ? m_consumers
                : m_playingConsumers;
            targets.reserve(recipients.size());
            for (WallpaperSurface *s : recipients) {
                targets.emplace_back(s);
            }
        }
        auto self = weak_from_this();
        for (const auto &ptr : targets) {
            if (!ptr) continue;
            QMetaObject::invokeMethod(
                ptr.data(),
                [ptr, self, seq, animated, notifyMeta]() {
                    if (!ptr) return;
                    auto src = self.lock();
                    if (!src || ptr->m_shared.get() != src.get()) return;
                    if (notifyMeta) {
                        ptr->onSourceMetaChanged(animated);
                    }
                    ptr->onSourceFrameUpdated(seq);
                },
                Qt::QueuedConnection
            );
        }
    }

    void runVideoLoop()
    {
        auto trimAfterClose = []() {
#ifdef __linux__
            malloc_trim(0);
#endif
        };

        VideoDecoder decoder;
        if (!decoder.open(m_path, m_targetSize)) {
            return;
        }
        bool decoderOpen = true;
        double resumePtsSec = 0.0;

        QImage frameBuf;
        int delayMs = 33;
        if (!decoder.readNextFrame(frameBuf, delayMs) || frameBuf.isNull()) {
            decoder.close();
            trimAfterClose();
            return;
        }
        publishFrame(frameBuf, true, true);

        using Clock = std::chrono::steady_clock;
        auto nextDeadline = Clock::now() + std::chrono::milliseconds(std::max(1, delayMs));

        while (true) {
            bool needReopen = false;
            {
                std::unique_lock<std::mutex> lock(m_mu);
                if (m_stop || g_shuttingDown.load(std::memory_order_acquire)) {
                    break;
                }
                if (m_playingConsumers.empty()) {
                    // Brief grace period before releasing FFmpeg's DPB + scaler so quick Alt-Tabs
                    // resume instantaneously while sustained pauses (Static mode or fullscreen apps)
                    // drop RAM back to a single frozen frame.
                    if (decoderOpen) {
                        m_cv.wait_for(
                            lock,
                            std::chrono::seconds(3),
                            [this]() {
                                return m_stop
                                    || g_shuttingDown.load(std::memory_order_acquire)
                                    || !m_playingConsumers.empty();
                            }
                        );
                        if (m_stop || g_shuttingDown.load(std::memory_order_acquire)) {
                            break;
                        }
                        if (m_playingConsumers.empty()) {
                            lock.unlock();
                            resumePtsSec = decoder.currentTimestampSec();
                            frameBuf = QImage();
                            decoder.close();
                            decoderOpen = false;
                            trimAfterClose();
                            lock.lock();
                        }
                    }
                    while (!m_stop && !g_shuttingDown.load(std::memory_order_acquire) && m_playingConsumers.empty()) {
                        m_cv.wait(lock);
                    }
                    if (m_stop || g_shuttingDown.load(std::memory_order_acquire)) {
                        break;
                    }
                    nextDeadline = Clock::now();
                    needReopen = !decoderOpen;
                }
            }

            if (needReopen) {
                if (!decoder.open(m_path, m_targetSize)) {
                    break;
                }
                decoderOpen = true;
                if (resumePtsSec > 0.2) {
                    decoder.seekSeconds(resumePtsSec);
                }
                nextDeadline = Clock::now();
            }

            const auto now = Clock::now();
            if (nextDeadline > now) {
                std::unique_lock<std::mutex> lock(m_mu);
                m_cv.wait_until(
                    lock,
                    nextDeadline,
                    [this]() { return m_stop || g_shuttingDown.load(std::memory_order_acquire) || m_playingConsumers.empty(); }
                );
                if (m_stop || g_shuttingDown.load(std::memory_order_acquire)) {
                    break;
                }
                if (m_playingConsumers.empty()) {
                    continue;
                }
            }

            if (!decoder.readNextFrame(frameBuf, delayMs) || frameBuf.isNull()) {
                break;
            }
            publishFrame(frameBuf, true, false);

            // Monotonic target-deadline pacing avoids cumulative wakeup/decode drift.
            const auto after = Clock::now();
            nextDeadline += std::chrono::milliseconds(std::max(1, delayMs));
            if (nextDeadline < after - std::chrono::milliseconds(250)) {
                nextDeadline = after;
            }
        }

        if (decoderOpen) {
            frameBuf = QImage();
            decoder.close();
            trimAfterClose();
        }
    }

    void runLoop()
    {
        WorkerGuard workerGuard;
        if (g_shuttingDown.load(std::memory_order_acquire) || m_path.isEmpty() || !QFileInfo::exists(m_path)) {
            return;
        }

        if (isVideoWallpaperPath(m_path)) {
            runVideoLoop();
            return;
        }

        auto reader = std::make_unique<QImageReader>();
        bool animated = false;
        QSize scaled;
        openReader(*reader, animated, scaled);

        QImage first = reader->read();
        if (first.isNull()) {
            return;
        }
        int delayMs = animated ? clampedDelayMs(reader->nextImageDelay()) : 0;
        publishFrame(std::move(first), animated, true);

        if (!animated) {
            return;
        }

        QElapsedTimer frameTimer;
        frameTimer.start();

        while (true) {
            {
                std::unique_lock<std::mutex> lock(m_mu);
                if (m_stop || g_shuttingDown.load(std::memory_order_acquire)) {
                    return;
                }
                while (!m_stop && !g_shuttingDown.load(std::memory_order_acquire) && m_playingConsumers.empty()) {
                    m_cv.wait(lock);
                    frameTimer.restart();
                }
                if (m_stop || g_shuttingDown.load(std::memory_order_acquire)) {
                    return;
                }
            }

            const qint64 elapsed = frameTimer.elapsed();
            const qint64 remaining = delayMs - elapsed;
            if (remaining > 1) {
                std::unique_lock<std::mutex> lock(m_mu);
                m_cv.wait_for(
                    lock,
                    std::chrono::milliseconds(remaining),
                    [this]() { return m_stop || g_shuttingDown.load(std::memory_order_acquire) || m_playingConsumers.empty(); }
                );
                if (m_stop || g_shuttingDown.load(std::memory_order_acquire)) {
                    return;
                }
                if (m_playingConsumers.empty()) {
                    continue;
                }
            }

            frameTimer.restart();

            QImage next = reader->read();
            if (next.isNull()) {
                // Reached EOF: reopen decoder to loop seamlessly from frame 0.
                reader = std::make_unique<QImageReader>();
                openReader(*reader, animated, scaled);
                next = reader->read();
                if (next.isNull()) {
                    return;
                }
            }
            delayMs = clampedDelayMs(reader->nextImageDelay());
            publishFrame(std::move(next), true, false);
        }
    }

    QString m_key;
    QString m_path;
    QSize m_targetSize;

    mutable std::mutex m_mu;
    std::condition_variable m_cv;
    bool m_started = false;
    bool m_stop = false;
    std::thread m_worker;

    QImage m_frame;
    quint64 m_seq = 0;
    bool m_animated = false;

    std::set<WallpaperSurface *> m_consumers;
    std::set<WallpaperSurface *> m_playingConsumers;
};

namespace {

std::mutex g_registryMutex;
QHash<QString, std::weak_ptr<WallpaperSource>> g_registry;

void waitForAllWorkersOnShutdown()
{
    g_shuttingDown.store(true, std::memory_order_release);
    std::vector<std::shared_ptr<WallpaperSource>> live;
    {
        std::lock_guard<std::mutex> lock(g_registryMutex);
        for (auto it = g_registry.begin(); it != g_registry.end(); ++it) {
            if (auto s = it.value().lock()) {
                live.push_back(std::move(s));
            }
        }
        g_registry.clear();
    }
    for (const auto &s : live) {
        s->stopAsync();
    }
    live.clear();
    std::unique_lock<std::mutex> lock(g_workerCountMu);
    g_workerCountCv.wait_for(lock, std::chrono::seconds(2), []() { return g_activeWorkers <= 0; });
}

std::shared_ptr<WallpaperSource> acquireSource(const QString &path, const QSize &targetSize)
{
    ensurePostRoutineRegistered();
    const QSize effective = (targetSize.isValid() && targetSize.width() > 0 && targetSize.height() > 0)
        ? targetSize
        : computeDefaultMaxScreenSize();
    const QString key = cacheKeyFor(path, effective);

    std::lock_guard<std::mutex> lock(g_registryMutex);
    auto it = g_registry.find(key);
    if (it != g_registry.end()) {
        if (auto existing = it.value().lock(); existing && !existing->isStopping()) {
            return existing;
        }
        g_registry.erase(it);
    }

    auto created = std::make_shared<WallpaperSource>(key, path, effective);
    g_registry.insert(key, created);
    return created;
}

void pruneRegistryEntry(const QString &key)
{
    std::lock_guard<std::mutex> lock(g_registryMutex);
    auto it = g_registry.find(key);
    if (it != g_registry.end()) {
        auto s = it.value().lock();
        if (!s || s->isStopping()) {
            g_registry.erase(it);
        }
    }
}

} // namespace

WallpaperSurface::WallpaperSurface(QQuickItem *parent)
    : QQuickItem(parent)
{
    setFlag(ItemHasContents, true);
}

WallpaperSurface::~WallpaperSurface()
{
    detachSource();
}

void WallpaperSurface::setSource(const QString &source)
{
    if (m_source == source) {
        return;
    }
    m_source = source;
    emit sourceChanged();
    attachSource();
}

void WallpaperSurface::setPlaying(bool playing)
{
    if (m_playing == playing) {
        return;
    }
    m_playing = playing;
    if (m_shared && m_consumerRegistered) {
        m_shared->setConsumerPlaying(this, m_playing);
    }
    emit playingChanged();
}

void WallpaperSurface::setSmooth(bool smooth)
{
    if (m_smooth == smooth) {
        return;
    }
    m_smooth = smooth;
    emit smoothChanged();
    update();
}

void WallpaperSurface::setTargetSize(const QSize &size)
{
    if (m_targetSize == size) {
        return;
    }
    m_targetSize = size;
    emit targetSizeChanged();
    if (!m_source.isEmpty()) {
        attachSource();
    }
}

void WallpaperSurface::attachSource()
{
    const QString path = normalizeLocalPath(m_source);
    if (path.isEmpty()) {
        detachSource();
        if (m_ready) {
            m_ready = false;
            emit readyChanged();
        }
        if (m_animated) {
            m_animated = false;
            emit animatedChanged();
        }
        m_lastFrame = QImage();
        m_uploadedSeq = 0;
        update();
        return;
    }

    auto next = acquireSource(path, m_targetSize);
    if (m_shared.get() == next.get()) {
        if (m_consumerRegistered) {
            m_shared->setConsumerPlaying(this, m_playing);
        }
        return;
    }

    detachSource();
    if (!next->addConsumer(this, m_playing)) {
        // Source began stopping concurrently; acquire a fresh one and register.
        next = acquireSource(path, m_targetSize);
        if (!next->addConsumer(this, m_playing)) {
            return;
        }
    }
    m_shared = std::move(next);
    m_uploadedSeq = 0;
    m_forceTextureUpload = true;
    m_consumerRegistered = true;

    const bool nowAnimated = m_shared->isAnimated();
    const bool nowReady = m_shared->isReady();
    if (m_animated != nowAnimated) {
        m_animated = nowAnimated;
        emit animatedChanged();
    }
    if (m_ready != nowReady) {
        m_ready = nowReady;
        emit readyChanged();
    }
    if (nowReady) {
        update();
        emit frameReady();
    } else {
        m_shared->start();
    }
}

void WallpaperSurface::detachSource()
{
    if (!m_shared) {
        return;
    }
    const QString key = m_shared->key();
    bool noConsumersLeft = false;
    if (m_consumerRegistered) {
        noConsumersLeft = m_shared->removeConsumer(this);
        m_consumerRegistered = false;
    }
    if (noConsumersLeft) {
        m_shared->stopAsync();
    }
    m_shared.reset();
    pruneRegistryEntry(key);
}

void WallpaperSurface::onSourceMetaChanged(bool animated)
{
    if (m_animated != animated) {
        m_animated = animated;
        emit animatedChanged();
    }
}

void WallpaperSurface::onSourceFrameUpdated(quint64 /*seq*/)
{
    const bool firstReady = !m_ready;
    if (firstReady) {
        m_ready = true;
        emit readyChanged();
    }
    update();
    if (firstReady) {
        emit frameReady();
    }
}

void WallpaperSurface::releaseResources()
{
    m_lastFrame = QImage();
    m_forceTextureUpload = true;
}

// Persistent QRhiTexture-backed QSGTexture so animated/video wallpapers update GPU memory
// in-place without allocating & freeing a brand-new texture every frame.
class ReusableRhiWallpaperTexture final : public QSGTexture
{
public:
    ReusableRhiWallpaperTexture() = default;
    ~ReusableRhiWallpaperTexture() override
    {
        delete m_rhiTex;
        m_rhiTex = nullptr;
    }

    qint64 comparisonKey() const override
    {
        return m_rhiTex ? reinterpret_cast<qint64>(m_rhiTex) : reinterpret_cast<qint64>(this);
    }
    QRhiTexture *rhiTexture() const override { return m_rhiTex; }
    QSize textureSize() const override { return m_size; }
    bool hasAlphaChannel() const override { return m_hasAlpha; }
    bool hasMipmaps() const override { return false; }

    void setPendingImage(const QImage &img, QRhi *rhi)
    {
        if (img.isNull() || !rhi) return;
        const QSize sz = img.size();
        const bool alpha = img.hasAlphaChannel();
        const QRhiTexture::Format fmt = QRhiTexture::BGRA8;
        if (!m_rhiTex || m_rhi != rhi || m_size != sz || m_format != fmt) {
            delete m_rhiTex;
            m_rhiTex = rhi->newTexture(fmt, sz, 1, {});
            if (m_rhiTex && !m_rhiTex->create()) {
                delete m_rhiTex;
                m_rhiTex = nullptr;
            }
            m_rhi = rhi;
            m_size = sz;
            m_format = fmt;
        }
        m_hasAlpha = alpha;
        m_pendingImage = img;
        m_dirty = true;
    }

    void commitTextureOperations(QRhi * /*rhi*/, QRhiResourceUpdateBatch *resourceUpdates) override
    {
        if (!m_dirty || !m_rhiTex || !resourceUpdates || m_pendingImage.isNull()) {
            return;
        }
        QRhiTextureSubresourceUploadDescription sub(m_pendingImage);
        resourceUpdates->uploadTexture(m_rhiTex, QRhiTextureUploadDescription(QRhiTextureUploadEntry(0, 0, sub)));
        m_dirty = false;
        m_pendingImage = QImage();
    }

private:
    QRhi *m_rhi = nullptr;
    QRhiTexture *m_rhiTex = nullptr;
    QRhiTexture::Format m_format = QRhiTexture::BGRA8;
    QSize m_size;
    bool m_hasAlpha = false;
    bool m_dirty = false;
    QImage m_pendingImage;
};

QSGNode *WallpaperSurface::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *)
{
    auto *node = static_cast<QSGSimpleTextureNode *>(oldNode);
    if (!m_shared || !window()) {
        delete node;
        return nullptr;
    }

    auto [frame, seq] = m_shared->latestFrame();
    if (frame.isNull() || seq == 0) {
        delete node;
        return nullptr;
    }

    const bool needNewTexture = !node || !node->texture() || m_forceTextureUpload || m_uploadedSeq != seq;
    if (!node) {
        node = new QSGSimpleTextureNode();
        node->setOwnsTexture(true);
    }

    if (needNewTexture) {
        if (QRhi *rhi = window()->rhi()) {
            auto *rhiTex = dynamic_cast<ReusableRhiWallpaperTexture *>(node->texture());
            if (!rhiTex) {
                rhiTex = new ReusableRhiWallpaperTexture();
                rhiTex->setFiltering(m_smooth ? QSGTexture::Linear : QSGTexture::Nearest);
                node->setTexture(rhiTex);
            }
            rhiTex->setPendingImage(frame, rhi);
            node->markDirty(QSGNode::DirtyMaterial);
            m_uploadedSeq = seq;
            m_lastFrame = frame;
            m_lastSmooth = m_smooth;
            m_forceTextureUpload = false;
        } else {
            const auto opts = frame.hasAlphaChannel()
                ? QQuickWindow::TextureHasAlphaChannel
                : QQuickWindow::TextureIsOpaque;
            QSGTexture *tex = window()->createTextureFromImage(frame, opts);
            if (tex) {
                tex->setFiltering(m_smooth ? QSGTexture::Linear : QSGTexture::Nearest);
                node->setTexture(tex);
                m_uploadedSeq = seq;
                m_lastFrame = frame;
                m_lastSmooth = m_smooth;
                m_forceTextureUpload = false;
            }
        }
    } else if (m_lastSmooth != m_smooth && node->texture()) {
        node->texture()->setFiltering(m_smooth ? QSGTexture::Linear : QSGTexture::Nearest);
        m_lastSmooth = m_smooth;
    }

    const QRectF bounds = boundingRect();
    node->setRect(bounds);
    node->setSourceRect(computeCoverSourceRect(m_lastFrame.size(), bounds));
    return node;
}
