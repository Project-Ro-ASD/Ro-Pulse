/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

// ro-pulse-weather: ro-weather'ın konumu için Open-Meteo'dan bir rapor alır, stdout'a tek bir JSON nesnesi yazar ve
// kapanır. Pulse onu yalnız hava sayfası açılınca çalıştırır.
//
//   ro-pulse-weather                 rapor, çıkış 0; konum yoksa 2; zaman aşımı ya da hata 1
//   ro-pulse-weather --search METİN  yer arar: [{"name", "source"}], çıkış 0; hata 1
//
// Pencere açmaz; QCoreApplication yeterli. rorc'a hiç yazmaz.

#include "weatherjson.h"

#include <QCommandLineParser>
#include <QCoreApplication>
#include <QDateTime>
#include <QJsonDocument>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QTimer>

#include <KConfigGroup>
#include <KLocalizedString>
#include <KSharedConfig>

#include <cstdio>
#include <functional>

using namespace Qt::StringLiterals;

namespace
{

// Pulse süreci ~15 sn'de bekler; bütün istekler bu sürede bitmezse çıkılır.
constexpr int TimeoutMs = 12000;

enum Exit {
    Ok = 0,
    Failed = 1,
    NotConfigured = 2,
};

void printJson(const QJsonDocument &doc)
{
    const QByteArray out = doc.toJson(QJsonDocument::Compact) + '\n';
    std::fwrite(out.constData(), 1, size_t(out.size()), stdout);
    std::fflush(stdout);
}

void fail(int code, const QString &message)
{
    std::fprintf(stderr, "ro-pulse-weather: %s\n", qUtf8Printable(message));
    QCoreApplication::exit(code);
}

QString translateCondition(const QString &text)
{
    return i18ndc("ro-pulse-weather", "weather condition", text.toUtf8().constData());
}

// Testler yerel bir sunucu kullanabilsin diye iki adres de RO_PULSE_WEATHER_API ile değişir.
QString apiBase(const QString &address)
{
    const QString base = qEnvironmentVariable("RO_PULSE_WEATHER_API");
    return base.isEmpty() ? address : base;
}

QString language()
{
    return QLocale::system().name().section(u'_', 0, 0);
}

class Client
{
public:
    using Handler = std::function<void(const QByteArray &)>;
    using PlacesHandler = std::function<void(const QList<RoPulseWeather::Place> &)>;

    void search(const QString &text, PlacesHandler handler)
    {
        const QString base = apiBase(u"https://geocoding-api.open-meteo.com"_s);
        get(RoPulseWeather::searchUrl(base, text, language()), [handler = std::move(handler)](const QByteArray &body) {
            const auto places = RoPulseWeather::parseSearch(body);
            if (!places) {
                fail(Failed, u"the place search answer could not be read"_s);
                return;
            }
            handler(*places);
        });
    }

    void report(const RoPulseWeather::Place &place, RoPulseWeather::Options options)
    {
        const QString base = apiBase(u"https://api.open-meteo.com"_s);
        get(RoPulseWeather::forecastUrl(base, place), [options = std::move(options)](const QByteArray &body) mutable {
            options.fetched = QDateTime::currentSecsSinceEpoch();
            const auto report = RoPulseWeather::forecastToJson(body, options);
            if (!report) {
                fail(Failed, u"the weather answer could not be read"_s);
                return;
            }
            printJson(QJsonDocument(*report));
            QCoreApplication::exit(Ok);
        });
    }

private:
    void get(const QUrl &url, Handler handler)
    {
        QNetworkRequest request(url);
        QNetworkReply *reply = m_network.get(request);
        QObject::connect(reply, &QNetworkReply::finished, reply, [reply, handler = std::move(handler)] {
            reply->deleteLater();
            if (reply->error() != QNetworkReply::NoError) {
                fail(Failed, reply->errorString());
                return;
            }
            handler(reply->readAll());
        });
    }

    QNetworkAccessManager m_network;
};

} // namespace

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    QCoreApplication::setApplicationName(u"ro-pulse-weather"_s);
    QCoreApplication::setApplicationVersion(QStringLiteral(RO_PULSE_VERSION));
    // İstek bitince QEventLoopLocker uygulamayı yanıt işlenmeden kapatmasın.
    QCoreApplication::setQuitLockEnabled(false);

    QCommandLineParser parser;
    parser.setApplicationDescription(u"Prints the Open-Meteo weather report for the Ro weather location as JSON."_s);
    parser.addHelpOption();
    parser.addVersionOption();
    const QCommandLineOption searchOption(u"search"_s, u"Search places and print them as a JSON array."_s, u"text"_s);
    parser.addOption(searchOption);
    parser.process(app);

    Client client;
    if (parser.isSet(searchOption)) {
        const QString query = parser.value(searchOption).trimmed();
        if (query.isEmpty()) {
            printJson(QJsonDocument(QJsonArray()));
            return Ok;
        }
        client.search(query, [](const QList<RoPulseWeather::Place> &places) {
            printJson(QJsonDocument(RoPulseWeather::placesToJson(places)));
            QCoreApplication::exit(Ok);
        });
    } else {
        // ro-weather ile ortak ayar: ~/.config/rorc [Weather].
        const KSharedConfigPtr rorc = KSharedConfig::openConfig(u"rorc"_s, KConfig::NoGlobals);
        const KConfigGroup weather(rorc, u"Weather"_s);
        const QString source = weather.readEntry("source", QString()).trimmed();
        RoPulseWeather::Options options;
        options.unit = weather.readEntry("temperatureUnit", 0) == 1 ? RoPulseWeather::Unit::Fahrenheit : RoPulseWeather::Unit::Celsius;
        options.locale = QLocale::system();
        options.translateCondition = translateCondition;

        if (const auto place = RoPulseWeather::parseSource(source)) {
            options.place = place->name;
            client.report(*place, options);
        } else if (const auto legacy = RoPulseWeather::parseLegacySource(source)) {
            // Eski kaynak: yeri adıyla bul. Yeni kaynağı rorc'a ro-weather ya da ayar sayfası yazar.
            options.place = legacy->name;
            client.search(legacy->name, [&client, legacy, options](const QList<RoPulseWeather::Place> &places) {
                const auto match = RoPulseWeather::bestMatch(places, legacy->countryCode);
                if (!match) {
                    fail(NotConfigured, u"the saved place was not found; choose the location again"_s);
                    return;
                }
                client.report(*match, options);
            });
        } else {
            std::fprintf(stderr, "ro-pulse-weather: no weather location configured (rorc [Weather] source)\n");
            return NotConfigured;
        }
    }

    QTimer::singleShot(TimeoutMs, &app, [] {
        fail(Failed, u"timed out waiting for Open-Meteo"_s);
    });
    return QCoreApplication::exec();
}
