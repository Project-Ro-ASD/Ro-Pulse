/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

#pragma once

#include <KQuickManagedConfigModule>

#include <KConfigWatcher>

#include <QPointer>
#include <QProcess>
#include <QVariantList>

#include "ropulsesettings.h"

class RoPulseData;

class RoPulse : public KQuickManagedConfigModule
{
    Q_OBJECT

    Q_PROPERTY(RoPulseSettings *settings READ settings CONSTANT)
    // Preset whose values the current settings match exactly; empty when none does.
    Q_PROPERTY(QString currentPreset READ currentPreset NOTIFY currentPresetChanged)

    // ~/.config/rorc [Weather] source, shared with the ro-weather widget.
    Q_PROPERTY(QString weatherSource READ weatherSource WRITE setWeatherSource NOTIFY weatherSourceChanged)
    Q_PROPERTY(QString weatherPlace READ weatherPlace NOTIFY weatherSourceChanged)

    // Place search through ro-pulse-weather --search.
    Q_PROPERTY(QVariantList places READ places NOTIFY searchChanged)
    Q_PROPERTY(SearchState searchState READ searchState NOTIFY searchChanged)

public:
    enum SearchState {
        Idle,
        Searching,
        Found,
        NotFound,
        Failed,
        HelperMissing,
    };
    Q_ENUM(SearchState)

    RoPulse(QObject *parent, const KPluginMetaData &data);
    ~RoPulse() override;

    RoPulseSettings *settings() const;
    QString currentPreset() const;

    QString weatherSource() const;
    void setWeatherSource(const QString &source);
    QString weatherPlace() const;

    QVariantList places() const;
    SearchState searchState() const;

    // Defaults plus the preset's differences, same as preset() in pulse-core's config.rs.
    Q_INVOKABLE void applyPreset(const QString &name);
    // Back to the top center of the primary screen.
    Q_INVOKABLE void resetPosition();
    Q_INVOKABLE void searchPlaces(const QString &text);
    Q_INVOKABLE void clearSearch();

public Q_SLOTS:
    void load() override;
    void save() override;

Q_SIGNALS:
    void currentPresetChanged();
    void weatherSourceChanged();
    void searchChanged();

private Q_SLOTS:
    void updateCurrentPreset();

private:
    bool isSaveNeeded() const override;
    void setSearchResult(SearchState state, const QVariantList &places = {});

    RoPulseData *const m_data;
    KConfigWatcher::Ptr m_watcher;
    QString m_currentPreset;
    QString m_weatherSource;
    QString m_savedWeatherSource;
    QVariantList m_places;
    SearchState m_searchState = Idle;
    QPointer<QProcess> m_search;
};
