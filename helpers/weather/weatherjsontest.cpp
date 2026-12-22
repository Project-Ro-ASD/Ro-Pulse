/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

#include "weatherjson.h"

#include <QTest>
#include <QUrlQuery>

using namespace Qt::StringLiterals;
using namespace RoPulseWeather;

namespace
{

// api.open-meteo.com/v1/forecast yanıtının biçimi (2026-12).
const QByteArray Report = R"({"latitude":41.0,"longitude":29.0,"timezone":"Europe/Istanbul",
 "current_units":{"temperature_2m":"°C"},
 "current":{"time":"2026-12-18T21:00","interval":900,"temperature_2m":4.04,"apparent_temperature":-0.2,"weather_code":2,"is_day":0},
 "daily":{"time":["2026-12-18","2026-12-19","2026-12-20","2026-12-21","2026-12-22"],"weather_code":[61,0,95,3,3],
  "temperature_2m_max":[7.1,null,12.0,9.0,8.0],"temperature_2m_min":[2.0,1.5,5.0,4.0,3.0]}})";

const QByteArray Search = R"({"results":[
 {"id":745044,"name":"İstanbul","latitude":41.01384,"longitude":28.94966,"country_code":"TR","country":"Türkiye","admin1":"İstanbul"},
 {"id":1,"name":"Ankara|x","latitude":-25.5,"longitude":45.0,"country_code":"MG","country":"Madagaskar"},
 {"id":2,"name":"Konumsuz"}],"generationtime_ms":0.5})";

Options turkish(Unit unit = Unit::Celsius)
{
    Options o;
    o.unit = unit;
    o.locale = QLocale(QLocale::Turkish, QLocale::Turkey);
    o.fetched = 1797600000;
    o.place = u"İstanbul, İstanbul, Türkiye"_s;
    return o;
}

} // namespace

class WeatherJsonTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void report()
    {
        const auto w = forecastToJson(Report, turkish());
        QVERIFY(w);
        // Sözleşme (docs/CONFIG.md): Pulse'un Weather yapısının alanları.
        QCOMPARE(w->keys(),
                 QStringList({u"condition"_s, u"credit"_s, u"days"_s, u"feels_like"_s, u"fetched"_s, u"icon"_s, u"place"_s, u"temperature"_s, u"unit"_s}));
        QCOMPARE(w->value(u"place"_s).toString(), u"İstanbul"_s);
        QCOMPARE(w->value(u"icon"_s).toString(), u"weather-clouds-night"_s);
        QCOMPARE(w->value(u"condition"_s).toString(), u"Partly cloudy"_s);
        QCOMPARE(w->value(u"temperature"_s).toDouble(), 4.0);
        QCOMPARE(w->value(u"feels_like"_s).toDouble(), -0.2);
        QCOMPARE(w->value(u"unit"_s).toString(), u"°C"_s);
        QCOMPARE(w->value(u"credit"_s).toString(), u"Open-Meteo.com (CC BY 4.0)"_s);
        QCOMPARE(w->value(u"fetched"_s).toInteger(), 1797600000);

        const QJsonArray days = w->value(u"days"_s).toArray();
        QCOMPARE(days.size(), MaxDays);
        QCOMPARE(days.at(0)[u"day"_s].toString(), u"Cum"_s);
        QCOMPARE(days.at(1)[u"day"_s].toString(), u"Cmt"_s);
        QCOMPARE(days.at(1)[u"icon"_s].toString(), u"weather-clear"_s);
        QVERIFY(days.at(1)[u"high"_s].isNull());
        QCOMPARE(days.at(2)[u"high"_s].toDouble(), 12.0);
    }

    void fahrenheit()
    {
        const auto w = forecastToJson(Report, turkish(Unit::Fahrenheit));
        QVERIFY(w);
        QCOMPARE(w->value(u"unit"_s).toString(), u"°F"_s);
        QCOMPARE(w->value(u"temperature"_s).toDouble(), 39.3);
        QCOMPARE(w->value(u"days"_s).toArray().at(2)[u"high"_s].toDouble(), 53.6);
    }

    void missingObservation()
    {
        Options o = turkish();
        o.translateCondition = [](const QString &text) {
            return text == u"Slight rain"_s ? u"Hafif yağmur"_s : text;
        };
        const auto w = forecastToJson(R"({"daily":{"time":["2026-12-18"],"weather_code":[61],"temperature_2m_max":[],"temperature_2m_min":[2]}})", o);
        QVERIFY(w);
        QVERIFY(w->value(u"temperature"_s).isNull());
        QVERIFY(w->value(u"feels_like"_s).isNull());
        QCOMPARE(w->value(u"icon"_s).toString(), u"weather-showers"_s);
        QCOMPARE(w->value(u"condition"_s).toString(), u"Hafif yağmur"_s);
        QVERIFY(w->value(u"days"_s).toArray().at(0)[u"high"_s].isNull());
    }

    void badReports()
    {
        for (const QByteArray &json : {QByteArray(), QByteArray("{}"), QByteArray("[]"), QByteArray("{\"current\":"), QByteArray("<html>"),
                                       QByteArray(R"({"error":true,"reason":"Latitude must be in range"})")}) {
            QVERIFY2(!forecastToJson(json, turkish()), json.constData());
        }
    }

    void places()
    {
        const auto found = parseSearch(Search);
        QVERIFY(found);
        QCOMPARE(found->size(), 2);
        const QJsonArray list = placesToJson(*found);
        QCOMPARE(list.at(0)[u"name"_s].toString(), u"İstanbul, İstanbul, Türkiye"_s);
        QCOMPARE(list.at(0)[u"source"_s].toString(), u"openmeteo|41.0138|28.9497|İstanbul, İstanbul, Türkiye"_s);
        // Addaki "|" kaynağı bölmesin.
        QCOMPARE(list.at(1)[u"source"_s].toString(), u"openmeteo|-25.5|45|Ankara x, Madagaskar"_s);
        QVERIFY(parseSource(list.at(1)[u"source"_s].toString()));

        QCOMPARE(bestMatch(*found, u"MG"_s)->countryCode, u"MG"_s);
        QCOMPARE(bestMatch(*found, u"US"_s)->countryCode, u"TR"_s);
        QVERIFY(!bestMatch({}, u"TR"_s));

        const auto none = parseSearch(R"({"generationtime_ms":0.1})");
        QVERIFY(none && none->isEmpty());
        QVERIFY(!parseSearch("bozuk"));
    }

    void sources()
    {
        QCOMPARE(formatCoordinate(41.01384), u"41.0138"_s);
        QCOMPARE(formatCoordinate(-0.00001), u"0"_s);
        QCOMPARE(formatCoordinate(100), u"100"_s);

        const auto place = parseSource(u"openmeteo|41.0138|28.9497|İstanbul"_s);
        QVERIFY(place);
        QCOMPARE(place->name, u"İstanbul"_s);
        QCOMPARE(place->latitude, 41.0138);
        for (const QString &bad : {u""_s, u"openmeteo|41|29"_s, u"openmeteo|41|29| "_s, u"openmeteo||29|A"_s, u"openmeteo|91|29|A"_s, u"openmeteo|nan|29|A"_s,
                                   u"bbcukmet|weather|Ankara|1"_s}) {
            QVERIFY2(!parseSource(bad), qPrintable(bad));
        }

        const auto legacy = parseLegacySource(u"bbcukmet|weather|Ankara, Turkey, TR|323786"_s);
        QVERIFY(legacy);
        QCOMPARE(legacy->name, u"Ankara"_s);
        QCOMPARE(legacy->countryCode, u"TR"_s);
        QVERIFY(!parseLegacySource(u"bbcukmet|weather|"_s));
        QVERIFY(!parseLegacySource(u"openmeteo|41|29|A"_s));
    }

    void urls()
    {
        const QUrl search = searchUrl(u"https://x"_s, u"a&b +ş"_s, u"tr"_s);
        QCOMPARE(QUrlQuery(search).queryItemValue(u"name"_s, QUrl::FullyDecoded), u"a&b +ş"_s);
        QVERIFY(search.toEncoded().contains("name=a%26b%20%2B%C5%9F&"));
        const QUrl forecast = forecastUrl(u"https://x"_s, *parseSource(u"openmeteo|41.0138|28.9497|İstanbul"_s));
        QVERIFY(forecast.toEncoded().startsWith("https://x/v1/forecast?latitude=41.0138&longitude=28.9497&"));
        // Yer adı sunucuya gitmez.
        QVERIFY(!forecast.toString().contains(u"stanbul"_s));
    }
};

QTEST_GUILESS_MAIN(WeatherJsonTest)

#include "weatherjsontest.moc"
