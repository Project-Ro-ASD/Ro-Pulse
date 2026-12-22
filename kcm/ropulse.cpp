/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

#include "ropulse.h"

#include "ropulsedata.h"
#include "ropulsesettings.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QJsonArray>
#include <QJsonDocument>
#include <QMetaProperty>
#include <QStandardPaths>

#include <KConfigGroup>
#include <kconfig_version.h>
#include <KPluginFactory>
#include <KSharedConfig>

#include <qqml.h>

#include <algorithm>

using namespace Qt::StringLiterals;

K_PLUGIN_FACTORY_WITH_JSON(RoPulseFactory, "kcm_ro_pulse.json", registerPlugin<RoPulse>(); registerPlugin<RoPulseData>();)

namespace
{

// Same order and values as PRESETS / preset() in crates/pulse-core/src/config.rs. Keys are kcfg entry names;
// every entry not listed keeps its default.
const QStringList PresetNames = {
    u"default"_s,
    u"simple"_s,
    u"vivid"_s,
    u"focus"_s,
    u"panel"_s,
    u"glass"_s,
    u"ro"_s,
    u"lowpower"_s,
};

QVariantMap presetValues(const QString &name)
{
    if (name == u"simple"_s) {
        return {
            {u"Idle"_s, u"hide"_s},
            {u"AlbumArt"_s, u"off"_s},
            {u"Size"_s, u"s"_s},
            {u"Animation"_s, u"smooth"_s},
            {u"EventDuration"_s, u"s"_s},
            {u"ModuleWeather"_s, false},
            {u"ModuleTimer"_s, false},
            {u"ModuleBluetooth"_s, false},
        };
    }
    if (name == u"vivid"_s) {
        return {
            {u"AlbumArt"_s, u"vivid"_s},
            {u"Accent"_s, u"pink"_s},
            {u"Size"_s, u"l"_s},
            {u"EventDuration"_s, u"l"_s},
        };
    }
    if (name == u"focus"_s) {
        return {
            {u"Idle"_s, u"hide"_s},
            {u"Fullscreen"_s, u"never"_s},
            {u"EventDuration"_s, u"s"_s},
            {u"ModuleBluetooth"_s, false},
        };
    }
    if (name == u"panel"_s) {
        return {
            {u"Surface"_s, u"gray"_s},
            {u"Shape"_s, u"soft"_s},
            {u"Position"_s, u"left"_s},
            {u"Expand"_s, u"click"_s},
        };
    }
    if (name == u"glass"_s) {
        return {
            {u"Surface"_s, u"glass"_s},
            {u"Accent"_s, u"green"_s},
            {u"Shape"_s, u"soft"_s},
            {u"Animation"_s, u"smooth"_s},
        };
    }
    if (name == u"ro"_s) {
        return {
            {u"Surface"_s, u"ro"_s},
            {u"AlbumArt"_s, u"off"_s},
        };
    }
    if (name == u"lowpower"_s) {
        return {
            {u"Animation"_s, u"off"_s},
            {u"AlbumArt"_s, u"off"_s},
            {u"Idle"_s, u"hide"_s},
            {u"EventDuration"_s, u"s"_s},
            {u"ModuleWeather"_s, false},
        };
    }
    return {};
}

// Hazır ayarlar görünüm ve davranıştır: Pulse'u açıp kapatmaz, Kontrol Merkezi ile yerleşime ve adanın ekranına
// dokunmaz. PositionX yalnız sürüklenen adada (Position=free) anlamlıdır.
bool presetItem(const QString &name)
{
    return name != u"Enabled"_s && name != u"Output"_s && name != u"PositionX"_s && !name.startsWith(u"Place"_s);
}

// kconfig_compiler names the property after the entry with a lowercase first letter.
QByteArray propertyName(const QString &entry)
{
    return (entry.left(1).toLower() + entry.mid(1)).toLatin1();
}

KSharedConfigPtr rorc()
{
    return KSharedConfig::openConfig(u"rorc"_s, KConfig::NoGlobals);
}

} // namespace

RoPulse::RoPulse(QObject *parent, const KPluginMetaData &data)
    : KQuickManagedConfigModule(parent, data)
    , m_data(new RoPulseData(this))
{
    const auto uri = "org.kde.private.kcm_ro_pulse";
    qmlRegisterAnonymousType<RoPulseSettings>(uri, 1);
    qmlRegisterUncreatableType<RoPulse>(uri, 1, 0, "RoPulse", u"Use the kcm context property"_s);

    // Any setting change can make the page match (or stop matching) a preset.
    const QMetaObject *meta = settings()->metaObject();
    const QMetaMethod update = metaObject()->method(metaObject()->indexOfSlot("updateCurrentPreset()"));
    for (int i = meta->propertyOffset(); i < meta->propertyCount(); ++i) {
        const QMetaProperty property = meta->property(i);
        if (property.hasNotifySignal()) {
            connect(settings(), property.notifySignal(), this, update);
        }
    }
    updateCurrentPreset();

    // Ada sürüklenince Pulse yeni yerini yazar; sayfa açıksa onu göstersin. Kaydedilmemiş değişiklik varsa
    // dokunulmaz: KConfig yalnız sayfada değişen anahtarları yazdığı için sürüklenen yer yine de ezilmez.
    m_watcher = KConfigWatcher::create(settings()->sharedConfig());
    connect(m_watcher.data(), &KConfigWatcher::configChanged, this, [this](const KConfigGroup &group, const QByteArrayList &names) {
        if (group.name() == u"General"_s && (names.contains("Position") || names.contains("Edge") || names.contains("PositionX") || names.contains("Output")) && !needsSave()) {
            load();
        }
    });
}

RoPulse::~RoPulse() = default;

RoPulseSettings *RoPulse::settings() const
{
    return m_data->settings();
}

QString RoPulse::currentPreset() const
{
    return m_currentPreset;
}

void RoPulse::updateCurrentPreset()
{
    QString match;
    const auto items = settings()->items();
    for (const QString &name : PresetNames) {
        const QVariantMap values = presetValues(name);
        const bool equal = std::all_of(items.cbegin(), items.cend(), [&values](const KConfigSkeletonItem *item) {
            if (!presetItem(item->name())) {
                return true;
            }
            return item->isEqual(values.value(item->name(), item->getDefault()));
        });
        if (equal) {
            match = name;
            break;
        }
    }
    if (match != m_currentPreset) {
        m_currentPreset = match;
        Q_EMIT currentPresetChanged();
    }
}

void RoPulse::applyPreset(const QString &name)
{
    if (!PresetNames.contains(name)) {
        return;
    }
    const QVariantMap values = presetValues(name);
    // Through the generated setters, so QML bindings and the "changed" state follow.
    const auto items = settings()->items();
    for (const KConfigSkeletonItem *item : items) {
        if (!presetItem(item->name())) {
            continue;
        }
        settings()->setProperty(propertyName(item->name()).constData(), values.value(item->name(), item->getDefault()));
    }
}

void RoPulse::resetPosition()
{
    settings()->setPosition(settings()->defaultPositionValue());
    settings()->setEdge(settings()->defaultEdgeValue());
    settings()->setPositionX(settings()->defaultPositionXValue());
    settings()->setOutput(QString());
}

QString RoPulse::weatherSource() const
{
    return m_weatherSource;
}

void RoPulse::setWeatherSource(const QString &source)
{
    if (source == m_weatherSource) {
        return;
    }
    m_weatherSource = source;
    Q_EMIT weatherSourceChanged();
    settingsChanged();
}

QString RoPulse::weatherPlace() const
{
    // "openmeteo|41.0138|28.9497|İstanbul", or "bbcukmet|weather|Ankara, Turkey, TR|323786" from older versions.
    return m_weatherSource.startsWith(u"openmeteo|"_s) ? m_weatherSource.section(u'|', 3) : m_weatherSource.section(u'|', 2, 2);
}

QVariantList RoPulse::places() const
{
    return m_places;
}

RoPulse::SearchState RoPulse::searchState() const
{
    return m_searchState;
}

void RoPulse::setSearchResult(SearchState state, const QVariantList &places)
{
    m_searchState = state;
    m_places = places;
    Q_EMIT searchChanged();
}

void RoPulse::clearSearch()
{
    if (m_search) {
        m_search->disconnect(this);
        m_search->kill();
        m_search->deleteLater();
        m_search = nullptr;
    }
    setSearchResult(Idle);
}

void RoPulse::searchPlaces(const QString &text)
{
    clearSearch();
    const QString query = text.trimmed();
    if (query.isEmpty()) {
        return;
    }

    // The helper owns the requests to Open-Meteo and the parsing of its answers; the page only shows the list.
    const QString helper = QStandardPaths::findExecutable(u"ro-pulse-weather"_s);
    if (helper.isEmpty()) {
        setSearchResult(HelperMissing);
        return;
    }

    auto *process = new QProcess(this);
    m_search = process;
    connect(process, &QProcess::finished, this, [this, process](int code, QProcess::ExitStatus status) {
        process->deleteLater();
        m_search = nullptr;
        const QJsonDocument doc = QJsonDocument::fromJson(process->readAllStandardOutput());
        if (status != QProcess::NormalExit || code != 0 || !doc.isArray()) {
            setSearchResult(Failed);
            return;
        }
        const QVariantList list = doc.array().toVariantList();
        setSearchResult(list.isEmpty() ? NotFound : Found, list);
    });
    connect(process, &QProcess::errorOccurred, this, [this, process](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) {
            process->deleteLater();
            m_search = nullptr;
            setSearchResult(Failed);
        }
    });
    setSearchResult(Searching);
    process->start(helper, {u"--search"_s, query});
}

bool RoPulse::isSaveNeeded() const
{
    return m_weatherSource != m_savedWeatherSource;
}

void RoPulse::load()
{
    KQuickManagedConfigModule::load();

    const KSharedConfigPtr config = rorc();
    config->reparseConfiguration();
    m_savedWeatherSource = KConfigGroup(config, u"Weather"_s).readEntry("source", QString());
    m_weatherSource = m_savedWeatherSource;
    Q_EMIT weatherSourceChanged();
    updateCurrentPreset();
    settingsChanged();
}

void RoPulse::save()
{
    // The location is shared with ro-weather; only this key is written, through KConfig.
    if (m_weatherSource != m_savedWeatherSource) {
        const KSharedConfigPtr config = rorc();
        KConfigGroup(config, u"Weather"_s).writeEntry("source", m_weatherSource, KConfig::Notify);
#if KCONFIG_VERSION >= QT_VERSION_CHECK(6, 33, 0)
        config->syncNow();
#else
        config->sync();
#endif
        m_savedWeatherSource = m_weatherSource;
    }

    KQuickManagedConfigModule::save();

    // Ask a running Pulse to re-read ro-pulserc and rorc. Not started if missing; errors are ignored.
    // Kapatıldıysa Pulse bu çağrıda kendini kapatır (Enabled=false).
    auto message = QDBusMessage::createMethodCall(u"org.ro.Pulse"_s, u"/org/ro/Pulse"_s, u"org.ro.Pulse"_s, u"Reload"_s);
    message.setAutoStartService(false);
    QDBusConnection::sessionBus().send(message);

    // Açıldıysa hemen başlat (çalışıyorsa systemd bir şey yapmaz). Oturum açılışında birim zaten başlar;
    // Pulse Enabled=false okursa hemen çıkar.
    if (settings()->enabled()) {
        QProcess::startDetached(u"systemctl"_s, {u"--user"_s, u"start"_s, u"ro-pulse.service"_s});
    }
}

#include "ropulse.moc"
