/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

#include "weatherjson.h"

#include <QStringList>

#include <cmath>
#include <optional>

using namespace Qt::StringLiterals;

namespace RoPulseWeather
{
namespace
{

// KUnitConversion birim kimlikleri (motor "Temperature Unit" ve "Wind Speed Unit" olarak verir).
constexpr int Kelvin = 6000;
constexpr int Fahrenheit = 6002;
constexpr int MeterPerSecond = 9000;
constexpr int KilometerPerHour = 9001;
constexpr int MilePerHour = 9002;
constexpr int Knot = 9005;

// Motorun sayısı; yoksa ya da "N/A", "N/U" gibi bir yazıysa boş.
std::optional<double> number(const QVariant &value)
{
    if (!value.isValid() || value.isNull()) {
        return std::nullopt;
    }
    bool ok = false;
    const double n = value.toString().trimmed().toDouble(&ok);
    if (!ok || !std::isfinite(n)) {
        return std::nullopt;
    }
    return n;
}

std::optional<double> toCelsius(std::optional<double> value, int unit)
{
    if (!value) {
        return std::nullopt;
    }
    if (unit == Fahrenheit) {
        return (*value - 32.0) * 5.0 / 9.0;
    }
    if (unit == Kelvin) {
        return *value - 273.15;
    }
    return value;
}

QJsonValue temperatureJson(std::optional<double> celsius, Unit unit)
{
    if (!celsius) {
        return QJsonValue(QJsonValue::Null);
    }
    const double t = unit == Unit::Fahrenheit ? *celsius * 9.0 / 5.0 + 32.0 : *celsius;
    return std::round(t * 10.0) / 10.0;
}

std::optional<double> windKmh(const QVariantMap &data)
{
    const QVariant raw = data.value(u"Wind Speed"_s);
    if (raw.toString().compare(u"Calm"_s, Qt::CaseInsensitive) == 0) {
        return 0.0;
    }
    const auto speed = number(raw);
    if (!speed) {
        return std::nullopt;
    }
    switch (data.value(u"Wind Speed Unit"_s).toInt()) {
    case MeterPerSecond:
        return *speed * 3.6;
    case KilometerPerHour:
        return *speed;
    case MilePerHour:
        return *speed * 1.609344;
    case Knot:
        return *speed * 1.852;
    default:
        return std::nullopt;
    }
}

// Hissedilen sıcaklık: motor veriyorsa onunki (NOAA, Environment Canada), yoksa rüzgâr soğuğu ya da sıcaklık
// indeksi formülü; ikisi de uygulanmıyorsa hava sıcaklığının kendisi (NWS'in "feels like" tanımı).
std::optional<double> feelsLikeCelsius(const QVariantMap &data, std::optional<double> temperature, int unit)
{
    for (const auto &key : {u"Windchill"_s, u"Heat Index"_s, u"Humidex"_s}) {
        if (const auto value = toCelsius(number(data.value(key)), unit)) {
            return value;
        }
    }
    if (!temperature) {
        return std::nullopt;
    }
    const double t = *temperature;
    const auto wind = windKmh(data);
    if (t <= 10.0 && wind && *wind > 4.8) {
        const double v = std::pow(*wind, 0.16);
        return 13.12 + 0.6215 * t - 11.37 * v + 0.3965 * t * v;
    }
    const auto humidity = number(data.value(u"Humidity"_s));
    if (t >= 27.0 && humidity && *humidity >= 40.0) {
        const double f = t * 9.0 / 5.0 + 32.0;
        const double r = *humidity;
        const double hi = -42.379 + 2.04901523 * f + 10.14333127 * r - 0.22475541 * f * r - 0.00683783 * f * f - 0.05481717 * r * r
            + 0.00122874 * f * f * r + 0.00085282 * f * r * r - 0.00000199 * f * f * r * r;
        return (hi - 32.0) * 5.0 / 9.0;
    }
    return temperature;
}

QString capitalized(const QString &text, const QLocale &locale)
{
    if (text.isEmpty()) {
        return text;
    }
    return locale.toUpper(text.left(1)) + text.mid(1);
}

// "gün|simge|özet|en yüksek|en düşük|yağış"
QStringList forecastDay(const QVariantMap &data, int index)
{
    const QStringList parts = data.value(u"Short Forecast Day %1"_s.arg(index)).toString().split(u'|');
    return parts.size() >= 5 ? parts : QStringList();
}

} // namespace

bool isReport(const QVariantMap &data)
{
    return data.contains(u"Temperature"_s) || data.contains(u"Short Forecast Day 0"_s);
}

QJsonObject weatherToJson(const QVariantMap &data, const Options &options)
{
    const int unit = data.value(u"Temperature Unit"_s).toInt();
    const auto temperature = toCelsius(number(data.value(u"Temperature"_s)), unit);
    const QStringList today = forecastDay(data, 0);

    // Gözlem simgesi yoksa motor "weather-none-available" verir; o zaman bugünün tahmini (ro-weather gibi).
    QString icon = data.value(u"Condition Icon"_s).toString();
    if ((icon.isEmpty() || icon == u"weather-none-available"_s) && !today.isEmpty() && !today.at(1).isEmpty()) {
        icon = today.at(1);
    }
    if (icon.isEmpty()) {
        icon = u"weather-none-available"_s;
    }

    QString condition = data.value(u"Current Conditions"_s).toString().trimmed();
    if (condition.isEmpty() && !today.isEmpty()) {
        condition = today.at(2).trimmed();
    }
    if (!condition.isEmpty() && options.translateCondition) {
        condition = options.translateCondition(condition);
    }

    QString place = data.value(u"Place"_s).toString().section(u',', 0, 0).trimmed();
    if (place.isEmpty()) {
        place = options.fallbackPlace.section(u',', 0, 0).trimmed();
    }

    int total = data.value(u"Total Weather Days"_s).toInt();
    if (total <= 0) {
        while (!forecastDay(data, total).isEmpty()) {
            ++total;
        }
    }
    QJsonArray days;
    for (int i = 0; i < total && days.size() < MaxDays; ++i) {
        const QStringList parts = forecastDay(data, i);
        if (parts.isEmpty()) {
            continue;
        }
        const QDate date = options.today.addDays(i);
        days.append(QJsonObject{
            {u"day"_s, options.locale.dayName(date.dayOfWeek(), QLocale::ShortFormat)},
            {u"icon"_s, parts.at(1)},
            {u"high"_s, temperatureJson(toCelsius(number(parts.at(3)), unit), options.unit)},
            {u"low"_s, temperatureJson(toCelsius(number(parts.at(4)), unit), options.unit)},
        });
    }

    return QJsonObject{
        {u"place"_s, place},
        {u"icon"_s, icon},
        {u"condition"_s, capitalized(condition, options.locale)},
        {u"temperature"_s, temperatureJson(temperature, options.unit)},
        {u"feels_like"_s, temperatureJson(feelsLikeCelsius(data, temperature, unit), options.unit)},
        {u"unit"_s, options.unit == Unit::Fahrenheit ? u"°F"_s : u"°C"_s},
        {u"days"_s, days},
        {u"credit"_s, data.value(u"Credit"_s).toString()},
        {u"fetched"_s, options.fetched},
    };
}

SearchStatus searchStatus(const QString &validate)
{
    const QStringList parts = validate.split(u'|');
    if (parts.size() < 2) {
        return SearchStatus::Error;
    }
    if (parts.at(1) == u"valid"_s) {
        return SearchStatus::Valid;
    }
    if (parts.at(1) == u"invalid"_s) {
        return SearchStatus::NotFound;
    }
    return SearchStatus::Error;
}

QJsonArray parsePlaces(const QString &validate)
{
    QJsonArray places;
    if (searchStatus(validate) != SearchStatus::Valid) {
        return places;
    }
    const QStringList parts = validate.split(u'|');
    const QString ion = parts.at(0);
    for (qsizetype i = 2; i + 1 < parts.size(); ++i) {
        if (parts.at(i) != u"place"_s) {
            continue;
        }
        const QString name = parts.at(i + 1);
        QString extra;
        if (i + 3 < parts.size() && parts.at(i + 2) == u"extra"_s) {
            extra = parts.at(i + 3);
            i += 2;
        }
        ++i;
        if (name.isEmpty()) {
            continue;
        }
        QString source = ion + u"|weather|"_s + name;
        if (!extra.isEmpty()) {
            source += u'|' + extra;
        }
        places.append(QJsonObject{{u"name"_s, name}, {u"source"_s, source}});
    }
    return places;
}

} // namespace RoPulseWeather
