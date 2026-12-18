/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

#include "weatherjson.h"

#include <QTest>

using namespace Qt::StringLiterals;
using namespace RoPulseWeather;

class WeatherJsonTest : public QObject
{
    Q_OBJECT

private:
    // bbcukmet'in verdiği anahtarlar ve biçimler (plasma5support 6.8).
    static QVariantMap bbcReport()
    {
        return {
            {u"Place"_s, u"Ankara, Turkey, TR"_s},
            {u"Temperature"_s, 4},
            {u"Temperature Unit"_s, 6001},
            {u"Current Conditions"_s, u"Light Rain"_s},
            {u"Condition Icon"_s, u"weather-showers-scattered"_s},
            {u"Wind Speed"_s, 20},
            {u"Wind Speed Unit"_s, 9001},
            {u"Humidity"_s, 80},
            {u"Credit"_s, u"Data from BBC Weather"_s},
            {u"Total Weather Days"_s, 6},
            {u"Short Forecast Day 0"_s, u"Tonight|weather-clouds-night|Partly Cloudy|N/A|2|10"_s},
            {u"Short Forecast Day 1"_s, u"Sat|weather-showers|Light Rain|10|6|80"_s},
            {u"Short Forecast Day 2"_s, u"Sun|weather-clear|Sunny|12|5|0"_s},
            {u"Short Forecast Day 3"_s, u"Mon|weather-clouds|Light Cloud|9|4|5"_s},
            {u"Short Forecast Day 4"_s, u"Tue|weather-clouds|Light Cloud|8|3|5"_s},
        };
    }

    static Options turkish(Unit unit = Unit::Celsius)
    {
        Options o;
        o.unit = unit;
        o.today = QDate(2026, 12, 18); // Cuma
        o.locale = QLocale(QLocale::Turkish, QLocale::Turkey);
        o.fetched = 1797600000;
        return o;
    }

private Q_SLOTS:
    void report()
    {
        const QJsonObject w = weatherToJson(bbcReport(), turkish());
        QCOMPARE(w.value(u"place"_s).toString(), u"Ankara"_s);
        QCOMPARE(w.value(u"icon"_s).toString(), u"weather-showers-scattered"_s);
        QCOMPARE(w.value(u"condition"_s).toString(), u"Light Rain"_s);
        QCOMPARE(w.value(u"temperature"_s).toDouble(), 4.0);
        // Rüzgâr soğuğu: 4 °C, 20 km/s.
        QCOMPARE(w.value(u"feels_like"_s).toDouble(), -0.2);
        QCOMPARE(w.value(u"unit"_s).toString(), u"°C"_s);
        QCOMPARE(w.value(u"credit"_s).toString(), u"Data from BBC Weather"_s);
        QCOMPARE(w.value(u"fetched"_s).toInteger(), 1797600000);

        const QJsonArray days = w.value(u"days"_s).toArray();
        QCOMPARE(days.size(), MaxDays);
        QCOMPARE(days.at(0)[u"day"_s].toString(), u"Cum"_s);
        QCOMPARE(days.at(1)[u"day"_s].toString(), u"Cmt"_s);
        QVERIFY(days.at(0)[u"high"_s].isNull());
        QCOMPARE(days.at(0)[u"low"_s].toDouble(), 2.0);
        QCOMPARE(days.at(1)[u"icon"_s].toString(), u"weather-showers"_s);
        QCOMPARE(days.at(2)[u"high"_s].toDouble(), 12.0);
    }

    void fahrenheit()
    {
        const QJsonObject w = weatherToJson(bbcReport(), turkish(Unit::Fahrenheit));
        QCOMPARE(w.value(u"unit"_s).toString(), u"°F"_s);
        QCOMPARE(w.value(u"temperature"_s).toDouble(), 39.2);
        QCOMPARE(w.value(u"days"_s).toArray().at(2)[u"high"_s].toDouble(), 53.6);
    }

    void missingObservation()
    {
        QVariantMap data = bbcReport();
        data.insert(u"Temperature"_s, u"N/A"_s);
        data.insert(u"Condition Icon"_s, u"weather-none-available"_s);
        data.remove(u"Current Conditions"_s);
        data.remove(u"Place"_s);
        Options o = turkish();
        o.fallbackPlace = u"Ankara, Turkey, TR"_s;
        o.translateCondition = [](const QString &text) {
            return text == u"Partly Cloudy"_s ? u"parçalı bulutlu"_s : text;
        };
        const QJsonObject w = weatherToJson(data, o);
        QVERIFY(w.value(u"temperature"_s).isNull());
        QVERIFY(w.value(u"feels_like"_s).isNull());
        QCOMPARE(w.value(u"icon"_s).toString(), u"weather-clouds-night"_s);
        QCOMPARE(w.value(u"condition"_s).toString(), u"Parçalı bulutlu"_s);
        QCOMPARE(w.value(u"place"_s).toString(), u"Ankara"_s);
    }

    void engineFeelsLike()
    {
        QVariantMap data = bbcReport();
        data.insert(u"Temperature Unit"_s, 6002);
        data.insert(u"Temperature"_s, 50);
        data.insert(u"Windchill"_s, 41);
        const QJsonObject w = weatherToJson(data, turkish());
        QCOMPARE(w.value(u"temperature"_s).toDouble(), 10.0);
        QCOMPARE(w.value(u"feels_like"_s).toDouble(), 5.0);
    }

    void places()
    {
        const QString multiple = u"bbcukmet|valid|multiple|place|Ankara, Turkey, TR|extra|323786|place|Ankara, Iowa, US|extra|4846"_s;
        QCOMPARE(searchStatus(multiple), SearchStatus::Valid);
        const QJsonArray list = parsePlaces(multiple);
        QCOMPARE(list.size(), 2);
        QCOMPARE(list.at(0)[u"name"_s].toString(), u"Ankara, Turkey, TR"_s);
        QCOMPARE(list.at(0)[u"source"_s].toString(), u"bbcukmet|weather|Ankara, Turkey, TR|323786"_s);
        QCOMPARE(list.at(1)[u"source"_s].toString(), u"bbcukmet|weather|Ankara, Iowa, US|4846"_s);

        QCOMPARE(searchStatus(u"bbcukmet|invalid|multiple|xyzzy"_s), SearchStatus::NotFound);
        QVERIFY(parsePlaces(u"bbcukmet|invalid|multiple|xyzzy"_s).isEmpty());
        QCOMPARE(searchStatus(u"bbcukmet|timeout"_s), SearchStatus::Error);
        QCOMPARE(searchStatus(u"bbcukmet|malformed"_s), SearchStatus::Error);
    }
};

QTEST_GUILESS_MAIN(WeatherJsonTest)

#include "weatherjsontest.moc"
