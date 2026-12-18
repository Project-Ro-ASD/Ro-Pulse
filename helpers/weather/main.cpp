/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

// ro-pulse-weather: KDE hava motorundan (plasma5support "weather") ro-weather'ın konumu için bir rapor alır,
// stdout'a tek bir JSON nesnesi yazar ve kapanır. Pulse onu yalnız hava sayfası açılınca çalıştırır.
//
//   ro-pulse-weather                 rapor, çıkış 0; konum yoksa 2; zaman aşımı ya da hata 1
//   ro-pulse-weather --search METİN  yer arar: [{"name", "source"}], çıkış 0; hata 1
//
// Pencere açmaz; QCoreApplication yeterli.

#include "weatherjson.h"

#include <QCommandLineParser>
#include <QCoreApplication>
#include <QDateTime>
#include <QJsonArray>
#include <QJsonDocument>
#include <QTimer>

#include <KConfigGroup>
#include <KLocalizedString>
#include <KSharedConfig>

#include <Plasma5Support/DataEngine>
#include <Plasma5Support/DataEngineConsumer>

#include <cstdio>

using namespace Qt::StringLiterals;

namespace
{

// Pulse süreci ~15 sn'de bekler; motor bu sürede yanıt vermezse çıkılır.
constexpr int TimeoutMs = 12000;
// Rapor parça parça gelirse son parçayı da yakalamak için kısa bekleme.
constexpr int SettleMs = 300;
// ro-weather ve Ro ayar sayfası BBC sağlayıcısını kullanır.
const QString SearchIon = u"bbcukmet"_s;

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

// Motorun İngilizce koşul metnini KDE'nin kendi kataloğuyla çevirir (ro-weather'daki conditionLabel gibi).
QString translateCondition(const QString &text)
{
    const QString key = text.toLower();
    const QString translated = i18ndc("plasma_engine_weather", "weather condition", key.toUtf8().constData());
    return translated == key ? text : translated;
}

// connectSource, alıcıda dataUpdated(QString, Data) yuvası ister.
class Receiver : public QObject
{
    Q_OBJECT

public:
    using Handler = std::function<void(const Plasma5Support::DataEngine::Data &)>;

    explicit Receiver(QString source, Handler handler)
        : m_source(std::move(source))
        , m_handler(std::move(handler))
    {
    }

public Q_SLOTS:
    void dataUpdated(const QString &source, const Plasma5Support::DataEngine::Data &data)
    {
        if (source == m_source) {
            m_handler(data);
        }
    }

private:
    const QString m_source;
    const Handler m_handler;
};

} // namespace

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    QCoreApplication::setApplicationName(u"ro-pulse-weather"_s);
    QCoreApplication::setApplicationVersion(u"0.1.0"_s);
    // Motorun ağ işleri (KIO) bitince QEventLoopLocker uygulamayı rapor gelmeden kapatmasın.
    QCoreApplication::setQuitLockEnabled(false);

    QCommandLineParser parser;
    parser.setApplicationDescription(u"Prints the KDE weather report for the Ro weather location as JSON."_s);
    parser.addHelpOption();
    parser.addVersionOption();
    const QCommandLineOption searchOption(u"search"_s, u"Search places and print them as a JSON array."_s, u"text"_s);
    parser.addOption(searchOption);
    parser.process(app);

    const bool searching = parser.isSet(searchOption);
    const QString query = parser.value(searchOption).trimmed();
    if (searching && query.isEmpty()) {
        printJson(QJsonDocument(QJsonArray()));
        return Ok;
    }

    QString source;
    RoPulseWeather::Options options;
    if (searching) {
        source = SearchIon + u"|validate|"_s + query;
    } else {
        // ro-weather ile ortak ayar: ~/.config/rorc [Weather].
        const KSharedConfigPtr rorc = KSharedConfig::openConfig(u"rorc"_s, KConfig::NoGlobals);
        const KConfigGroup weather(rorc, u"Weather"_s);
        source = weather.readEntry("source", QString()).trimmed();
        const QStringList parts = source.split(u'|');
        if (parts.size() < 3 || parts.at(1) != u"weather"_s || parts.at(2).isEmpty()) {
            std::fprintf(stderr, "ro-pulse-weather: no weather location configured (rorc [Weather] source)\n");
            return NotConfigured;
        }
        options.unit = weather.readEntry("temperatureUnit", 0) == 1 ? RoPulseWeather::Unit::Fahrenheit : RoPulseWeather::Unit::Celsius;
        options.locale = QLocale::system();
        options.fallbackPlace = parts.at(2);
        options.translateCondition = translateCondition;
    }

    Plasma5Support::DataEngineConsumer consumer;
    Plasma5Support::DataEngine *engine = consumer.dataEngine(u"weather"_s);
    if (!engine || !engine->isValid()) {
        std::fprintf(stderr, "ro-pulse-weather: the KDE weather engine is not available\n");
        return Failed;
    }

    QTimer settle;
    settle.setSingleShot(true);
    settle.setInterval(SettleMs);
    Plasma5Support::DataEngine::Data report;

    QObject::connect(&settle, &QTimer::timeout, &app, [&] {
        options.today = QDate::currentDate();
        options.fetched = QDateTime::currentSecsSinceEpoch();
        printJson(QJsonDocument(RoPulseWeather::weatherToJson(report, options)));
        QCoreApplication::exit(Ok);
    });

    Receiver receiver(source, [&](const Plasma5Support::DataEngine::Data &data) {
        if (searching) {
            const QString validate = data.value(u"validate"_s).toString();
            if (validate.isEmpty()) {
                return;
            }
            if (RoPulseWeather::searchStatus(validate) == RoPulseWeather::SearchStatus::Error) {
                fail(Failed, u"place search failed: %1"_s.arg(validate));
                return;
            }
            printJson(QJsonDocument(RoPulseWeather::parsePlaces(validate)));
            QCoreApplication::exit(Ok);
            return;
        }
        if (RoPulseWeather::isReport(data)) {
            report = data;
            settle.start();
        }
    });

    QTimer::singleShot(TimeoutMs, &app, [] {
        fail(Failed, u"timed out waiting for the weather engine"_s);
    });

    engine->connectSource(source, &receiver);
    const int code = QCoreApplication::exec();
    engine->disconnectSource(source, &receiver);
    return code;
}

#include "main.moc"
