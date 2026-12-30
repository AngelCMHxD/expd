#include "VideoDecode.h"

#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QImageReader>
#include <QStandardPaths>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <vector>

#ifdef EXPD_HAVE_FFMPEG
extern "C" {
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/avutil.h>
#include <libavutil/hwcontext.h>
#include <libavutil/imgutils.h>
#include <libavutil/rational.h>
#include <libswscale/swscale.h>
}
#endif

namespace {

QSize videoCoverScaledSize(const QSize &orig, const QSize &maxBox)
{
    if (!orig.isValid() || orig.width() <= 0 || orig.height() <= 0) {
        return {};
    }
    if (!maxBox.isValid() || maxBox.width() <= 0 || maxBox.height() <= 0) {
        return orig;
    }
    if (orig.width() <= maxBox.width() && orig.height() <= maxBox.height()) {
        return orig;
    }
    return orig.scaled(maxBox, Qt::KeepAspectRatioByExpanding);
}

static std::atomic<quint64> g_thumbTmpSeq{1};
static constexpr int kMaxPosterCacheEntries = 200;
static constexpr qint64 kMaxPosterCacheBytes = 64LL * 1024 * 1024;
static constexpr int kMaxConsecutiveDecodeErrors = 32;

void pruneVideoThumbCache(const QString &dirPath)
{
    QDir dir(dirPath);
    QFileInfoList list = dir.entryInfoList(QDir::Files | QDir::NoDotAndDotDot, QDir::Time | QDir::Reversed);
    qint64 totalBytes = 0;
    for (const QFileInfo &fi : list) {
        totalBytes += fi.size();
    }
    int count = list.size();
    for (const QFileInfo &fi : list) {
        if (count <= kMaxPosterCacheEntries && totalBytes <= kMaxPosterCacheBytes) {
            break;
        }
        if (QFile::remove(fi.absoluteFilePath())) {
            --count;
            totalBytes -= fi.size();
        }
    }
}

QString videoThumbCachePath(const QString &path, const QSize &requestedSize)
{
    const QFileInfo fi(path);
    const QString cacheRoot = QStandardPaths::writableLocation(QStandardPaths::CacheLocation);
    const QString dirPath = cacheRoot.isEmpty()
        ? (QDir::homePath() + QLatin1String("/.cache/expd/video-thumbs"))
        : (cacheRoot + QLatin1String("/video-thumbs"));
    QDir().mkpath(dirPath);

    const QSize box = (requestedSize.isValid() && requestedSize.width() > 0 && requestedSize.height() > 0)
        ? requestedSize
        : QSize(320, 180);
    const QString key = QStringLiteral("%1|%2|%3|%4x%5")
                            .arg(fi.canonicalFilePath().isEmpty() ? path : fi.canonicalFilePath())
                            .arg(fi.size())
                            .arg(fi.lastModified().toMSecsSinceEpoch())
                            .arg(box.width())
                            .arg(box.height());
    const QByteArray hash = QCryptographicHash::hash(key.toUtf8(), QCryptographicHash::Sha1).toHex();
    return dirPath + QLatin1Char('/') + QString::fromLatin1(hash) + QLatin1String(".jpg");
}

} // namespace

bool isVideoWallpaperPath(const QString &path)
{
    const QString low = path.toLower();
    return low.endsWith(QLatin1String(".mp4"))
        || low.endsWith(QLatin1String(".m4v"))
        || low.endsWith(QLatin1String(".webm"))
        || low.endsWith(QLatin1String(".mov"))
        || low.endsWith(QLatin1String(".mkv"));
}

#ifdef EXPD_HAVE_FFMPEG

struct VideoDecoder::Impl {
    AVFormatContext *fmt = nullptr;
    AVCodecContext *codec = nullptr;
    AVBufferRef *hwDeviceCtx = nullptr;
    AVPixelFormat hwPixFmt = AV_PIX_FMT_NONE;
    AVPacket *pkt = nullptr;
    AVFrame *frame = nullptr;
    AVFrame *swFrame = nullptr;
    SwsContext *sws = nullptr;

    int streamIdx = -1;
    AVRational timeBase{1, 1000};
    int fallbackDelayMs = 33;
    int minFrameDelayMs = 12;
    int64_t lastPts = AV_NOPTS_VALUE;
    double lastPtsSec = 0.0;

    QString path;
    QSize maxSize;
    int swsSrcW = 0;
    int swsSrcH = 0;
    AVPixelFormat swsSrcFmt = AV_PIX_FMT_NONE;
    AVColorSpace swsSrcCs = AVCOL_SPC_UNSPECIFIED;
    AVColorRange swsSrcRange = AVCOL_RANGE_UNSPECIFIED;
    int outW = 0;
    int outH = 0;
    bool eofReached = false;
    bool singleFrameMode = false;
    std::vector<QImage> framePool;

    ~Impl() { close(); }

    void close()
    {
        framePool.clear();
        if (sws) {
            sws_freeContext(sws);
            sws = nullptr;
        }
        if (swFrame) {
            av_frame_free(&swFrame);
        }
        if (frame) {
            av_frame_free(&frame);
        }
        if (pkt) {
            av_packet_free(&pkt);
        }
        if (codec) {
            avcodec_free_context(&codec);
        }
        if (hwDeviceCtx) {
            av_buffer_unref(&hwDeviceCtx);
        }
        if (fmt) {
            avformat_close_input(&fmt);
        }
        hwPixFmt = AV_PIX_FMT_NONE;
        minFrameDelayMs = 12;
        streamIdx = -1;
        lastPts = AV_NOPTS_VALUE;
        lastPtsSec = 0.0;
        swsSrcW = 0;
        swsSrcH = 0;
        swsSrcFmt = AV_PIX_FMT_NONE;
        swsSrcCs = AVCOL_SPC_UNSPECIFIED;
        swsSrcRange = AVCOL_RANGE_UNSPECIFIED;
        outW = 0;
        outH = 0;
        eofReached = false;
        singleFrameMode = false;
    }

    bool open(const QString &filePath, const QSize &targetBox, bool singleFrame = false)
    {
        close();
        path = filePath;
        maxSize = targetBox;
        singleFrameMode = singleFrame;

        const QByteArray utf8 = filePath.toUtf8();
        if (avformat_open_input(&fmt, utf8.constData(), nullptr, nullptr) < 0 || !fmt) {
            close();
            return false;
        }
        if (avformat_find_stream_info(fmt, nullptr) < 0) {
            close();
            return false;
        }

        const AVCodec *dec = nullptr;
        streamIdx = av_find_best_stream(fmt, AVMEDIA_TYPE_VIDEO, -1, -1, &dec, 0);
        if (streamIdx < 0 || !dec) {
            close();
            return false;
        }

        // Discard non-video streams (audio, subtitles, data) so FFmpeg skips reading/buffering them.
        for (unsigned int i = 0; i < fmt->nb_streams; ++i) {
            if (static_cast<int>(i) != streamIdx) {
                fmt->streams[i]->discard = AVDISCARD_ALL;
            }
        }

        AVStream *stream = fmt->streams[streamIdx];
        timeBase = stream->time_base;

        const AVRational fps = av_guess_frame_rate(fmt, stream, nullptr);
        if (fps.num > 0 && fps.den > 0) {
            const double f = av_q2d(fps);
            if (f > 1.0 && f <= 240.0) {
                fallbackDelayMs = std::clamp(static_cast<int>(std::lround(1000.0 / f)), 12, 1000);
            }
        }

        codec = avcodec_alloc_context3(dec);
        if (!codec) {
            close();
            return false;
        }
        if (avcodec_parameters_to_context(codec, stream->codecpar) < 0) {
            close();
            return false;
        }
        // Keep decoder DPB / thread frame-buffering minimal:
        // - Thumbnails only need 1 frame -> single-threaded.
        // - <=1080p playback uses slice threading (avoids FF_THREAD_FRAME's extra buffered frames).
        // - >1080p (1440p/4K) keeps 2-thread frame+slice decoding for smooth high-res playback.
        const int srcW = stream->codecpar ? stream->codecpar->width : 0;
        const int srcH = stream->codecpar ? stream->codecpar->height : 0;
        // Pace high-res (>1080p) ambient video wallpapers at a 30fps floor to halve GPU/scaler bandwidth.
        minFrameDelayMs = (!singleFrame && (srcW > 1920 || srcH > 1080)) ? 33 : 12;

        if (!singleFrame) {
            static const AVHWDeviceType kHwTypes[] = {
                AV_HWDEVICE_TYPE_CUDA,
                AV_HWDEVICE_TYPE_VAAPI,
                AV_HWDEVICE_TYPE_VULKAN,
            };
            for (AVHWDeviceType hwType : kHwTypes) {
                for (int i = 0;; ++i) {
                    const AVCodecHWConfig *cfg = avcodec_get_hw_config(dec, i);
                    if (!cfg) break;
                    if ((cfg->methods & AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX) && cfg->device_type == hwType) {
                        if (av_hwdevice_ctx_create(&hwDeviceCtx, hwType, nullptr, nullptr, 0) >= 0 && hwDeviceCtx) {
                            hwPixFmt = cfg->pix_fmt;
                            codec->hw_device_ctx = av_buffer_ref(hwDeviceCtx);
                            codec->opaque = this;
                            codec->get_format = [](AVCodecContext *ctx, const enum AVPixelFormat *pixFmts) -> enum AVPixelFormat {
                                auto *self = static_cast<Impl *>(ctx->opaque);
                                for (const enum AVPixelFormat *p = pixFmts; *p != AV_PIX_FMT_NONE; ++p) {
                                    if (self && *p == self->hwPixFmt) {
                                        return *p;
                                    }
                                }
                                return pixFmts[0];
                            };
                        }
                        break;
                    }
                }
                if (hwDeviceCtx) break;
            }
        }

        if (singleFrame) {
            codec->thread_count = 1;
        } else if (srcW > 1920 || srcH > 1080) {
            codec->thread_count = 2;
            codec->thread_type = FF_THREAD_FRAME | FF_THREAD_SLICE;
        } else {
            codec->thread_count = 2;
            codec->thread_type = FF_THREAD_SLICE;
        }

        if (avcodec_open2(codec, dec, nullptr) < 0) {
            close();
            return false;
        }

        pkt = av_packet_alloc();
        frame = av_frame_alloc();
        swFrame = av_frame_alloc();
        if (!pkt || !frame || !swFrame) {
            close();
            return false;
        }

        return true;
    }

    static int swsColorspaceFor(AVColorSpace cs)
    {
        switch (cs) {
        case AVCOL_SPC_BT709:
            return SWS_CS_ITU709;
        case AVCOL_SPC_FCC:
            return SWS_CS_FCC;
        case AVCOL_SPC_BT470BG:
        case AVCOL_SPC_SMPTE170M:
            return SWS_CS_ITU601;
        case AVCOL_SPC_SMPTE240M:
            return SWS_CS_SMPTE240M;
#ifdef SWS_CS_BT2020
        case AVCOL_SPC_BT2020_NCL:
        case AVCOL_SPC_BT2020_CL:
            return SWS_CS_BT2020;
#endif
        default:
            return SWS_CS_ITU601;
        }
    }

    bool ensureScaler(int srcW, int srcH, AVPixelFormat srcFmt, AVColorSpace srcCs, AVColorRange srcRange)
    {
        if (srcW <= 0 || srcH <= 0 || srcFmt == AV_PIX_FMT_NONE) {
            return false;
        }
        if (sws && swsSrcW == srcW && swsSrcH == srcH && swsSrcFmt == srcFmt
            && swsSrcCs == srcCs && swsSrcRange == srcRange) {
            return true;
        }
        if (sws) {
            sws_freeContext(sws);
            sws = nullptr;
        }
        const QSize scaled = videoCoverScaledSize(QSize(srcW, srcH), maxSize);
        const int nextOutW = std::max(2, scaled.width());
        const int nextOutH = std::max(2, scaled.height());
        if (nextOutW != outW || nextOutH != outH) {
            framePool.clear();
        }
        outW = nextOutW;
        outH = nextOutH;
        sws = sws_getContext(
            srcW,
            srcH,
            srcFmt,
            outW,
            outH,
            AV_PIX_FMT_BGRA,
            SWS_BILINEAR,
            nullptr,
            nullptr,
            nullptr
        );
        if (!sws) {
            return false;
        }
        const int csId = (srcCs == AVCOL_SPC_UNSPECIFIED && srcH >= 720)
            ? SWS_CS_ITU709
            : swsColorspaceFor(srcCs);
        const int fullRange = (srcRange == AVCOL_RANGE_JPEG) ? 1 : 0;
        const int *srcCoeffs = sws_getCoefficients(csId);
        const int *dstCoeffs = sws_getCoefficients(SWS_CS_DEFAULT);
        sws_setColorspaceDetails(
            sws,
            srcCoeffs,
            fullRange,
            dstCoeffs,
            1, // full-range RGB output
            0,
            1 << 16,
            1 << 16
        );
        swsSrcW = srcW;
        swsSrcH = srcH;
        swsSrcFmt = srcFmt;
        swsSrcCs = srcCs;
        swsSrcRange = srcRange;
        return true;
    }

    int computeDelayMs()
    {
        int delay = fallbackDelayMs;
        const int64_t pts = (frame->best_effort_timestamp != AV_NOPTS_VALUE)
            ? frame->best_effort_timestamp
            : frame->pts;
        if (pts != AV_NOPTS_VALUE) {
            const double ptsSec = pts * av_q2d(timeBase);
            if (std::isfinite(ptsSec) && ptsSec >= 0.0) {
                lastPtsSec = ptsSec;
            }
        }
#if LIBAVUTIL_VERSION_INT >= AV_VERSION_INT(57, 28, 100)
        const int64_t frameDur = frame->duration;
#else
        const int64_t frameDur = frame->pkt_duration;
#endif
        if (frameDur > 0) {
            const double sec = frameDur * av_q2d(timeBase);
            if (sec > 0.004 && sec < 5.0) {
                delay = std::clamp(static_cast<int>(std::lround(sec * 1000.0)), 12, 1000);
            }
        } else if (pts != AV_NOPTS_VALUE && lastPts != AV_NOPTS_VALUE && pts > lastPts) {
            const double sec = (pts - lastPts) * av_q2d(timeBase);
            if (sec > 0.004 && sec < 5.0) {
                delay = std::clamp(static_cast<int>(std::lround(sec * 1000.0)), 12, 1000);
            }
        }
        // Always update lastPts so a subsequent frame without duration doesn't compute a stale delta.
        if (pts != AV_NOPTS_VALUE) {
            lastPts = pts;
        }
        return delay;
    }

    bool convertCurrentFrame(QImage &outImage, int &outDelayMs)
    {
        AVFrame *srcFrame = frame;
        if (hwPixFmt != AV_PIX_FMT_NONE && frame->format == hwPixFmt) {
            av_frame_unref(swFrame);
            if (av_hwframe_transfer_data(swFrame, frame, 0) < 0) {
                return false;
            }
            swFrame->pts = frame->pts;
            swFrame->best_effort_timestamp = frame->best_effort_timestamp;
            swFrame->colorspace = frame->colorspace;
            swFrame->color_range = frame->color_range;
            srcFrame = swFrame;
        }
        const auto pixFmt = static_cast<AVPixelFormat>(srcFrame->format);
        if (!ensureScaler(srcFrame->width, srcFrame->height, pixFmt, srcFrame->colorspace, srcFrame->color_range)) {
            return false;
        }

        // Reuse a detached RGB32 buffer from a bounded 3-slot pool so playback doesn't
        // mmap/munmap 8-33 MB buffers and trigger thousands of page faults per second.
        // Single-frame thumbnail/poster decodes skip the pool.
        QImage img;
        if (!singleFrameMode) {
            QImage *reusable = nullptr;
            for (QImage &slot : framePool) {
                if (slot.isDetached() && slot.width() == outW && slot.height() == outH
                    && slot.format() == QImage::Format_RGB32)
                {
                    std::atomic_thread_fence(std::memory_order_acquire);
                    reusable = &slot;
                    break;
                }
            }
            if (!reusable && framePool.size() < 3) {
                QImage fresh(outW, outH, QImage::Format_RGB32);
                if (fresh.isNull()) {
                    return false;
                }
                framePool.push_back(std::move(fresh));
                reusable = &framePool.back();
            }
            if (reusable) {
                uint8_t *dstData[4] = {reusable->bits(), nullptr, nullptr, nullptr};
                int dstLinesize[4] = {static_cast<int>(reusable->bytesPerLine()), 0, 0, 0};
                sws_scale(sws, srcFrame->data, srcFrame->linesize, 0, srcFrame->height, dstData, dstLinesize);
                img = *reusable;
            }
        }

        if (img.isNull()) {
            img = QImage(outW, outH, QImage::Format_RGB32);
            if (img.isNull()) {
                return false;
            }
            uint8_t *dstData[4] = {img.bits(), nullptr, nullptr, nullptr};
            int dstLinesize[4] = {static_cast<int>(img.bytesPerLine()), 0, 0, 0};
            sws_scale(sws, srcFrame->data, srcFrame->linesize, 0, srcFrame->height, dstData, dstLinesize);
        }

        outDelayMs = std::max(minFrameDelayMs, computeDelayMs());
        outImage = std::move(img);
        return true;
    }

    bool seekSeconds(double seconds)
    {
        if (!fmt || !codec || streamIdx < 0 || !std::isfinite(seconds) || seconds <= 0.0) {
            return false;
        }
        const int64_t ts = av_rescale_q(
            static_cast<int64_t>(seconds * AV_TIME_BASE),
            AV_TIME_BASE_Q,
            timeBase
        );
        if (av_seek_frame(fmt, streamIdx, ts, AVSEEK_FLAG_BACKWARD) >= 0) {
            avcodec_flush_buffers(codec);
            lastPts = AV_NOPTS_VALUE;
            eofReached = false;
            return true;
        }
        return false;
    }

    bool rewind()
    {
        lastPts = AV_NOPTS_VALUE;
        lastPtsSec = 0.0;
        eofReached = false;
        if (fmt && streamIdx >= 0) {
            const AVStream *stream = fmt->streams[streamIdx];
            const int64_t targetTs = (stream && stream->start_time != AV_NOPTS_VALUE)
                ? stream->start_time
                : 0;
            if (av_seek_frame(fmt, streamIdx, targetTs, AVSEEK_FLAG_BACKWARD) >= 0) {
                avcodec_flush_buffers(codec);
                return true;
            }
        }
        const QString savedPath = path;
        const QSize savedMax = maxSize;
        const bool savedSingle = singleFrameMode;
        return open(savedPath, savedMax, savedSingle);
    }

    bool readNextFrame(QImage &outImage, int &outDelayMs, bool allowLoop)
    {
        if (!fmt || !codec || !pkt || !frame) {
            return false;
        }

        int consecutiveErrors = 0;
        for (int attempt = 0; attempt < 2; ++attempt) {
            while (true) {
                int ret = avcodec_receive_frame(codec, frame);
                if (ret == 0) {
                    const bool ok = convertCurrentFrame(outImage, outDelayMs);
                    av_frame_unref(frame);
                    return ok;
                }
                if (ret == AVERROR_EOF) {
                    if (!allowLoop) {
                        return false;
                    }
                    if (!rewind()) {
                        return false;
                    }
                    break;
                }
                if (ret != AVERROR(EAGAIN)) {
                    if (ret == AVERROR_INVALIDDATA && ++consecutiveErrors <= kMaxConsecutiveDecodeErrors) {
                        continue;
                    }
                    return false;
                }

                if (eofReached) {
                    if (!allowLoop) {
                        return false;
                    }
                    if (!rewind()) {
                        return false;
                    }
                    break;
                }

                bool sent = false;
                while (av_read_frame(fmt, pkt) >= 0) {
                    if (pkt->stream_index == streamIdx) {
                        const int sret = avcodec_send_packet(codec, pkt);
                        av_packet_unref(pkt);
                        if (sret == AVERROR_INVALIDDATA) {
                            if (++consecutiveErrors <= kMaxConsecutiveDecodeErrors) {
                                continue;
                            }
                            return false;
                        }
                        if (sret < 0 && sret != AVERROR(EAGAIN)) {
                            return false;
                        }
                        consecutiveErrors = 0;
                        sent = true;
                        break;
                    }
                    av_packet_unref(pkt);
                }
                if (!sent) {
                    eofReached = true;
                    avcodec_send_packet(codec, nullptr); // flush decoder
                }
            }
        }
        return false;
    }
};

VideoDecoder::VideoDecoder()
    : m_impl(std::make_unique<Impl>())
{
}

VideoDecoder::~VideoDecoder() = default;

bool VideoDecoder::open(const QString &path, const QSize &maxSize)
{
    return m_impl->open(path, maxSize, false);
}

void VideoDecoder::close()
{
    m_impl->close();
}

bool VideoDecoder::seekSeconds(double seconds)
{
    return m_impl->seekSeconds(seconds);
}

double VideoDecoder::currentTimestampSec() const
{
    return m_impl->lastPtsSec;
}

bool VideoDecoder::readNextFrame(QImage &outImage, int &outDelayMs)
{
    return m_impl->readNextFrame(outImage, outDelayMs, true);
}

QImage decodeVideoThumbnail(const QString &path, const QSize &requestedSize)
{
    if (path.isEmpty() || !QFileInfo::exists(path)) {
        return {};
    }

    const QString cacheFile = videoThumbCachePath(path, requestedSize);
    if (QFileInfo::exists(cacheFile)) {
        QImageReader reader(cacheFile);
        QImage cached = reader.read();
        if (!cached.isNull()) {
            return cached;
        }
    }

    const QSize box = (requestedSize.isValid() && requestedSize.width() > 0 && requestedSize.height() > 0)
        ? requestedSize
        : QSize(320, 180);

    VideoDecoder::Impl dec;
    if (!dec.open(path, box, true)) {
        return {};
    }

    // For videos longer than ~1s, seek slightly past 0 to avoid pure-black fade-in frames.
    if (dec.fmt && dec.fmt->duration > AV_TIME_BASE) {
        const int64_t seekTs = std::min<int64_t>(dec.fmt->duration / 10, AV_TIME_BASE / 2);
        if (av_seek_frame(dec.fmt, -1, seekTs, AVSEEK_FLAG_BACKWARD) >= 0) {
            avcodec_flush_buffers(dec.codec);
        }
    }

    QImage img;
    int delayMs = 0;
    if (!dec.readNextFrame(img, delayMs, false)) {
        // Fallback from timestamp 0 if seeking landed past the only keyframe.
        if (dec.rewind()) {
            dec.readNextFrame(img, delayMs, false);
        }
    }

    if (!img.isNull()) {
        const quint64 seq = g_thumbTmpSeq.fetch_add(1, std::memory_order_relaxed);
        const QString tmpFile = QStringLiteral("%1.%2.%3.tmp.jpg")
            .arg(cacheFile)
            .arg(QCoreApplication::applicationPid())
            .arg(seq);
        if (img.save(tmpFile, "JPEG", 88)) {
            QFile::remove(cacheFile);
            if (QFile::rename(tmpFile, cacheFile)) {
                pruneVideoThumbCache(QFileInfo(cacheFile).absolutePath());
            } else {
                QFile::remove(tmpFile);
            }
        } else {
            QFile::remove(tmpFile);
        }
    }
    return img;
}

extern "C" int expdExtractVideoPoster(const char *videoPath, const char *outPath)
{
    if (!videoPath || !outPath) {
        return 0;
    }
    const QString path = QString::fromUtf8(videoPath);
    const QString dest = QString::fromUtf8(outPath);
    if (path.isEmpty() || dest.isEmpty() || !QFileInfo::exists(path)) {
        return 0;
    }

    VideoDecoder::Impl dec;
    if (!dec.open(path, QSize(1280, 720), true)) {
        return 0;
    }
    if (dec.fmt && dec.fmt->duration > AV_TIME_BASE) {
        const int64_t seekTs = std::min<int64_t>(dec.fmt->duration / 10, AV_TIME_BASE / 2);
        if (av_seek_frame(dec.fmt, -1, seekTs, AVSEEK_FLAG_BACKWARD) >= 0) {
            avcodec_flush_buffers(dec.codec);
        }
    }

    QImage img;
    int delayMs = 0;
    if (!dec.readNextFrame(img, delayMs, false)) {
        if (dec.rewind()) {
            dec.readNextFrame(img, delayMs, false);
        }
    }
    if (img.isNull()) {
        return 0;
    }
    return img.save(dest, "JPEG", 88) ? 1 : 0;
}

#else

struct VideoDecoder::Impl {};

VideoDecoder::VideoDecoder() = default;
VideoDecoder::~VideoDecoder() = default;

bool VideoDecoder::open(const QString &, const QSize &) { return false; }
void VideoDecoder::close() {}
bool VideoDecoder::seekSeconds(double) { return false; }
double VideoDecoder::currentTimestampSec() const { return 0.0; }
bool VideoDecoder::readNextFrame(QImage &, int &) { return false; }

QImage decodeVideoThumbnail(const QString &, const QSize &) { return {}; }
extern "C" int expdExtractVideoPoster(const char *, const char *) { return 0; }

#endif
