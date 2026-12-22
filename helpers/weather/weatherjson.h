/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

#pragma once

#include <QByteArray>
#include <QJsonArray>
#include <QJsonObject>
#include <QList>
#include <QLocale>
#include <QString>
#include <QUrl>

#include <functional>
#include <optional>

// Open-Meteo yanıtlarını Pulse'un beklediği JSON'a çevirir. Ağ ve ayar dosyası yok; yalnız veri dönüşümü (test
// edilebilsin diye). Kaynak biçimi, simgeler ve koşul metinleri ro-weather'ın openmeteo.js'iyle aynıdır.
namespace RoPulseWeather
{

// Pulse'a gösterilecek en çok gün sayısı (bugün dahil).
inline constexpr int MaxDays = 4;

inline constexpr QLatin1StringView Credit("Open-Meteo.com (CC BY 4.0)");

enum class Unit {
    Celsius,
    Fahrenheit,
};

struct Place {
    QString name;
    // "İstanbul, Türkiye": ad, bölge, ülke.
    QString label;
    QString countryCode;
    double latitude = 0;
    double longitude = 0;
};

struct Options {
    Unit unit = Unit::Celsius;
    QLocale locale;
    // Verinin alındığı an (UNIX sn).
    qint64 fetched = 0;
    QString place;
    // İngilizce koşul metnini çevirir; boşsa metin olduğu gibi kalır.
    std::function<QString(const QString &)> translateCondition;
};

// rorc [Weather] source: "openmeteo|<enlem>|<boylam>|<görünen ad>".
QString formatCoordinate(double value);
QString makeSource(const Place &place);
std::optional<Place> parseSource(const QString &source);

// KDE motorundan kalan eski kaynak: "bbcukmet|weather|Ankara, Turkey, TR|323786". Adı (ilk parça) ve varsa ülke kodu.
std::optional<Place> parseLegacySource(const QString &source);

QUrl forecastUrl(const QString &base, const Place &place);
QUrl searchUrl(const QString &base, const QString &text, const QString &language);

// Yer araması yanıtı. Bozuksa boş; sonuç yoksa boş liste.
std::optional<QList<Place>> parseSearch(const QByteArray &json);
// Pulse ayar sayfası için: [{"name", "source"}].
QJsonArray placesToJson(const QList<Place> &places);
// Aynı ülkedeki ilk yer, yoksa ilk sonuç.
std::optional<Place> bestMatch(const QList<Place> &places, const QString &countryCode);

// Pulse'un Weather yapısıyla aynı alanlar: place, icon, condition, temperature, feels_like, unit, days, credit, fetched.
// Yanıt bozuksa ya da içinde ne sıcaklık ne gün varsa boş.
std::optional<QJsonObject> forecastToJson(const QByteArray &json, const Options &options);

// WMO hava kodu.
QString iconFor(int code, bool isDay);
QString conditionText(int code);

} // namespace RoPulseWeather
