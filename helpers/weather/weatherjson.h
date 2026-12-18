/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

#pragma once

#include <QDate>
#include <QJsonArray>
#include <QJsonObject>
#include <QLocale>
#include <QString>
#include <QVariantMap>

#include <functional>

// KDE hava motorunun (plasma5support "weather") verisini Pulse'un beklediği JSON'a çevirir.
// Burada ağ, motor ya da ayar dosyası yok; yalnız veri dönüşümü (test edilebilsin diye).
namespace RoPulseWeather
{

enum class Unit {
    Celsius,
    Fahrenheit,
};

struct Options {
    Unit unit = Unit::Celsius;
    // Tahmin günü 0'ın tarihi; gün adları buradan hesaplanır.
    QDate today;
    QLocale locale;
    // Verinin alındığı an (UNIX sn).
    qint64 fetched = 0;
    // Motor "Place" vermezse kullanılacak ad (kaynaktaki yer adı).
    QString fallbackPlace;
    // Motorun İngilizce koşul metnini çevirir; boşsa metin olduğu gibi kalır.
    std::function<QString(const QString &)> translateCondition;
};

// Pulse'a gösterilecek en çok gün sayısı (bugün dahil).
inline constexpr int MaxDays = 4;

// Kaynaktan bir hava raporu geldi mi (gözlem ya da tahmin).
bool isReport(const QVariantMap &data);

// Pulse'un Weather yapısıyla aynı alanlar: place, icon, condition, temperature, feels_like, unit, days, credit, fetched.
QJsonObject weatherToJson(const QVariantMap &data, const Options &options);

enum class SearchStatus {
    Valid,
    // Yer bulunamadı: boş liste.
    NotFound,
    // Sağlayıcı yanıt vermedi ya da yanıt bozuk.
    Error,
};

// "<ion>|valid|multiple|place|<ad>|extra|<kimlik>|place|..." yanıtının durumu.
SearchStatus searchStatus(const QString &validate);

// Yanıttaki yerler: [{"name", "source"}], source = "<ion>|weather|<ad>|<kimlik>" (ro-weather ile aynı biçim).
QJsonArray parsePlaces(const QString &validate);

} // namespace RoPulseWeather
