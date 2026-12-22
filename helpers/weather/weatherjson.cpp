/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

#include "weatherjson.h"

#include <QDate>
#include <QJsonDocument>
#include <QStringList>
#include <QUrlQuery>

#include <cmath>

using namespace Qt::StringLiterals;

namespace RoPulseWeather
{
namespace
{

bool validCoordinates(double latitude, double longitude)
{
    return std::isfinite(latitude) && std::isfinite(longitude) && std::abs(latitude) <= 90.0 && std::abs(longitude) <= 180.0;
}

std::optional<double> number(const QJsonValue &value)
{
    if (!value.isDouble()) {
        return std::nullopt;
    }
    return value.toDouble();
}

QJsonValue temperatureJson(const QJsonValue &celsius, Unit unit)
{
    const auto value = number(celsius);
    if (!value) {
        return QJsonValue(QJsonValue::Null);
    }
    const double t = unit == Unit::Fahrenheit ? *value * 9.0 / 5.0 + 32.0 : *value;
    // "+ 0.0": -0.04 "-0" diye yazılmasın.
    return std::round(t * 10.0) / 10.0 + 0.0;
}

std::optional<QJsonObject> parseObject(const QByteArray &json)
{
    const QJsonDocument doc = QJsonDocument::fromJson(json);
    if (!doc.isObject() || doc.object().value(u"error"_s).toBool()) {
        return std::nullopt;
    }
    return doc.object();
}

QUrl withQuery(const QString &address, const QList<std::pair<QString, QString>> &items)
{
    QUrl url(address);
    QUrlQuery query;
    for (const auto &[key, value] : items) {
        query.addQueryItem(key, QString::fromLatin1(QUrl::toPercentEncoding(value)));
    }
    url.setQuery(query);
    return url;
}

} // namespace

QString formatCoordinate(double value)
{
    if (!std::isfinite(value)) {
        return u"0"_s;
    }
    QString text = QString::number(value, 'f', 4);
    while (text.endsWith(u'0')) {
        text.chop(1);
    }
    if (text.endsWith(u'.')) {
        text.chop(1);
    }
    return text == u"-0"_s ? u"0"_s : text;
}

QString makeSource(const Place &place)
{
    QString name = place.label.isEmpty() ? place.name : place.label;
    name = name.replace(u'|', u' ').simplified();
    return u"openmeteo|%1|%2|%3"_s.arg(formatCoordinate(place.latitude), formatCoordinate(place.longitude), name);
}

std::optional<Place> parseSource(const QString &source)
{
    const QStringList parts = source.split(u'|');
    if (parts.size() < 4 || parts.at(0) != u"openmeteo"_s) {
        return std::nullopt;
    }
    bool latitudeOk = false;
    bool longitudeOk = false;
    Place place;
    place.latitude = parts.at(1).trimmed().toDouble(&latitudeOk);
    place.longitude = parts.at(2).trimmed().toDouble(&longitudeOk);
    place.name = parts.sliced(3).join(u'|').trimmed();
    if (!latitudeOk || !longitudeOk || !validCoordinates(place.latitude, place.longitude) || place.name.isEmpty()) {
        return std::nullopt;
    }
    return place;
}

std::optional<Place> parseLegacySource(const QString &source)
{
    const QStringList parts = source.split(u'|');
    if (parts.size() < 3 || parts.at(0) != u"bbcukmet"_s) {
        return std::nullopt;
    }
    const QStringList names = parts.at(2).split(u',');
    Place place;
    // Open-Meteo "Ankara, Turkey, TR" diye aranınca sonuç vermez; yalnız yer adıyla verir.
    place.name = names.first().trimmed();
    if (place.name.isEmpty()) {
        return std::nullopt;
    }
    const QString last = names.last().trimmed();
    if (names.size() > 1 && last.size() == 2) {
        place.countryCode = last.toUpper();
    }
    return place;
}

QUrl forecastUrl(const QString &base, const Place &place)
{
    return withQuery(base + u"/v1/forecast"_s,
                     {
                         {u"latitude"_s, formatCoordinate(place.latitude)},
                         {u"longitude"_s, formatCoordinate(place.longitude)},
                         {u"current"_s, u"temperature_2m,apparent_temperature,weather_code,is_day"_s},
                         {u"daily"_s, u"weather_code,temperature_2m_max,temperature_2m_min"_s},
                         {u"timezone"_s, u"auto"_s},
                         {u"forecast_days"_s, QString::number(MaxDays)},
                     });
}

QUrl searchUrl(const QString &base, const QString &text, const QString &language)
{
    return withQuery(base + u"/v1/search"_s,
                     {
                         {u"name"_s, text},
                         {u"count"_s, u"8"_s},
                         {u"language"_s, language},
                         {u"format"_s, u"json"_s},
                     });
}

std::optional<QList<Place>> parseSearch(const QByteArray &json)
{
    const auto data = parseObject(json);
    if (!data) {
        return std::nullopt;
    }
    QList<Place> places;
    const QJsonArray results = data->value(u"results"_s).toArray();
    for (const QJsonValue &item : results) {
        const auto latitude = number(item[u"latitude"_s]);
        const auto longitude = number(item[u"longitude"_s]);
        Place place;
        place.name = item[u"name"_s].toString();
        if (place.name.isEmpty() || !latitude || !longitude || !validCoordinates(*latitude, *longitude)) {
            continue;
        }
        QStringList label{place.name, item[u"admin1"_s].toString(), item[u"country"_s].toString()};
        label.removeAll(QString());
        place.label = label.join(u", "_s);
        place.countryCode = item[u"country_code"_s].toString().toUpper();
        place.latitude = *latitude;
        place.longitude = *longitude;
        places.append(place);
    }
    return places;
}

QJsonArray placesToJson(const QList<Place> &places)
{
    QJsonArray out;
    for (const Place &place : places) {
        out.append(QJsonObject{{u"name"_s, place.label}, {u"source"_s, makeSource(place)}});
    }
    return out;
}

std::optional<Place> bestMatch(const QList<Place> &places, const QString &countryCode)
{
    if (places.isEmpty()) {
        return std::nullopt;
    }
    for (const Place &place : places) {
        if (!countryCode.isEmpty() && place.countryCode == countryCode) {
            return place;
        }
    }
    return places.first();
}

std::optional<QJsonObject> forecastToJson(const QByteArray &json, const Options &options)
{
    const auto data = parseObject(json);
    if (!data) {
        return std::nullopt;
    }
    const QJsonObject current = data->value(u"current"_s).toObject();
    const QJsonObject daily = data->value(u"daily"_s).toObject();
    const QJsonArray dates = daily.value(u"time"_s).toArray();
    const QJsonArray codes = daily.value(u"weather_code"_s).toArray();
    const QJsonArray highs = daily.value(u"temperature_2m_max"_s).toArray();
    const QJsonArray lows = daily.value(u"temperature_2m_min"_s).toArray();

    QJsonArray days;
    for (int i = 0; i < dates.size() && days.size() < MaxDays; ++i) {
        const QDate date = QDate::fromString(dates.at(i).toString(), Qt::ISODate);
        if (!date.isValid()) {
            continue;
        }
        // Dizinin dışı "undefined" verir, sayı değildir.
        days.append(QJsonObject{
            {u"day"_s, options.locale.dayName(date.dayOfWeek(), QLocale::ShortFormat)},
            {u"icon"_s, iconFor(codes.at(i).toInt(-1), true)},
            {u"high"_s, temperatureJson(highs.at(i), options.unit)},
            {u"low"_s, temperatureJson(lows.at(i), options.unit)},
        });
    }

    if (!number(current.value(u"temperature_2m"_s)) && days.isEmpty()) {
        return std::nullopt;
    }

    // Anlık kod yoksa bugünün tahmini.
    const auto now = number(current.value(u"weather_code"_s));
    const int code = now ? int(*now) : codes.at(0).toInt(-1);
    const bool isDay = current.value(u"is_day"_s).toInt(1) != 0;
    QString condition = code < 0 ? QString() : conditionText(code);
    if (!condition.isEmpty() && options.translateCondition) {
        condition = options.translateCondition(condition);
    }

    return QJsonObject{
        {u"place"_s, options.place.section(u',', 0, 0).trimmed()},
        {u"icon"_s, iconFor(code, isDay)},
        {u"condition"_s, condition},
        {u"temperature"_s, temperatureJson(current.value(u"temperature_2m"_s), options.unit)},
        {u"feels_like"_s, temperatureJson(current.value(u"apparent_temperature"_s), options.unit)},
        {u"unit"_s, options.unit == Unit::Fahrenheit ? u"°F"_s : u"°C"_s},
        {u"days"_s, days},
        {u"credit"_s, QString(Credit)},
        {u"fetched"_s, options.fetched},
    };
}

QString iconFor(int code, bool isDay)
{
    switch (code) {
    case 0:
        return isDay ? u"weather-clear"_s : u"weather-clear-night"_s;
    case 1:
        return isDay ? u"weather-few-clouds"_s : u"weather-few-clouds-night"_s;
    case 2:
        return isDay ? u"weather-clouds"_s : u"weather-clouds-night"_s;
    case 3:
        return u"weather-overcast"_s;
    case 45:
    case 48:
        return u"weather-fog"_s;
    case 51:
    case 53:
    case 55:
    case 80:
    case 81:
    case 82:
        return isDay ? u"weather-showers-scattered-day"_s : u"weather-showers-scattered-night"_s;
    case 56:
    case 57:
    case 66:
    case 67:
        return u"weather-freezing-rain"_s;
    case 61:
    case 63:
    case 65:
        return u"weather-showers"_s;
    case 71:
    case 73:
    case 75:
    case 77:
        return u"weather-snow"_s;
    case 85:
    case 86:
        return u"weather-snow-scattered"_s;
    case 95:
        return u"weather-storm"_s;
    case 96:
    case 99:
        return u"weather-hail"_s;
    default:
        return u"weather-none-available"_s;
    }
}

// Çeviriler: po/ ("weather condition"). Çeviri main.cpp'de yapılır; burada yalnız İngilizce metin.
QString conditionText(int code)
{
    switch (code) {
    case 0:
        return u"Clear sky"_s;
    case 1:
        return u"Mainly clear"_s;
    case 2:
        return u"Partly cloudy"_s;
    case 3:
        return u"Overcast"_s;
    case 45:
        return u"Fog"_s;
    case 48:
        return u"Depositing rime fog"_s;
    case 51:
        return u"Light drizzle"_s;
    case 53:
        return u"Moderate drizzle"_s;
    case 55:
        return u"Dense drizzle"_s;
    case 56:
    case 57:
        return u"Freezing drizzle"_s;
    case 61:
        return u"Slight rain"_s;
    case 63:
        return u"Moderate rain"_s;
    case 65:
        return u"Heavy rain"_s;
    case 66:
    case 67:
        return u"Freezing rain"_s;
    case 71:
        return u"Slight snow"_s;
    case 73:
        return u"Moderate snow"_s;
    case 75:
        return u"Heavy snow"_s;
    case 77:
        return u"Snow grains"_s;
    case 80:
        return u"Slight rain showers"_s;
    case 81:
        return u"Moderate rain showers"_s;
    case 82:
        return u"Violent rain showers"_s;
    case 85:
        return u"Slight snow showers"_s;
    case 86:
        return u"Heavy snow showers"_s;
    case 95:
        return u"Thunderstorm"_s;
    case 96:
        return u"Thunderstorm with slight hail"_s;
    case 99:
        return u"Thunderstorm with heavy hail"_s;
    default:
        return u"Unknown"_s;
    }
}

} // namespace RoPulseWeather
