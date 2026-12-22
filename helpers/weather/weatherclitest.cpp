/*
    SPDX-FileCopyrightText: 2026 Project Ro-ASD

    SPDX-License-Identifier: GPL-3.0-or-later
*/

// Programın kendisini yerel bir HTTP sunucusuna karşı çalıştırır: çıkış kodları ve stdout.

#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class WeatherCliTest : public QObject
{
    Q_OBJECT

    struct Result {
        int code = -1;
        QByteArray out;
        QByteArray err;
    };

    QTcpServer m_server;
    QHash<QByteArray, QByteArray> m_answers;
    QList<QByteArray> m_requests;
    QTemporaryDir m_config;

    QString rorc() const
    {
        return m_config.filePath(u"rorc"_s);
    }

    void setSource(const QByteArray &source, const QByteArray &extra = {})
    {
        QFile file(rorc());
        QVERIFY(file.open(QIODevice::WriteOnly));
        file.write("[Weather]\nsource=" + source + "\n" + extra);
    }

    Result run(const QStringList &args = {}, const QString &api = {})
    {
        QProcess process;
        QProcessEnvironment env = QProcessEnvironment::systemEnvironment();
        env.insert(u"XDG_CONFIG_HOME"_s, m_config.path());
        env.insert(u"XDG_CONFIG_DIRS"_s, m_config.path());
        env.insert(u"RO_PULSE_WEATHER_API"_s, api.isEmpty() ? u"http://127.0.0.1:%1"_s.arg(m_server.serverPort()) : api);
        env.insert(u"LC_ALL"_s, u"C.UTF-8"_s);
        env.remove(u"http_proxy"_s);
        process.setProcessEnvironment(env);
        m_requests.clear();
        process.start(QStringLiteral(HELPER), args);
        [&] {
            QTRY_COMPARE_WITH_TIMEOUT(process.state(), QProcess::NotRunning, 14000);
        }();
        return {process.exitCode(), process.readAllStandardOutput(), process.readAllStandardError()};
    }

private Q_SLOTS:
    void initTestCase()
    {
        QVERIFY(m_server.listen(QHostAddress::LocalHost));
        connect(&m_server, &QTcpServer::newConnection, this, [this] {
            QTcpSocket *socket = m_server.nextPendingConnection();
            connect(socket, &QTcpSocket::readyRead, this, [this, socket] {
                const QByteArray target = socket->readLine().split(' ').value(1);
                if (!target.startsWith('/')) {
                    return;
                }
                socket->readAll();
                m_requests.append(target);
                const QByteArray body = m_answers.value(target.left(target.indexOf('?')));
                const QByteArray status = body.isEmpty() ? "500 Error" : "200 OK";
                socket->write("HTTP/1.1 " + status + "\r\nConnection: close\r\nContent-Length: " + QByteArray::number(body.size()) + "\r\n\r\n" + body);
                socket->disconnectFromHost();
            });
        });
    }

    void init()
    {
        QFile::remove(rorc());
        m_answers = {
            {"/v1/forecast",
             R"({"current":{"temperature_2m":4,"apparent_temperature":1,"weather_code":0,"is_day":1},
                 "daily":{"time":["2026-12-18"],"weather_code":[3],"temperature_2m_max":[7],"temperature_2m_min":[2]}})"},
            {"/v1/search",
             R"({"results":[{"name":"Ankara","latitude":-25.4,"longitude":45.6,"country_code":"MG","country":"Madagaskar"},
                            {"name":"Ankara","latitude":39.91987,"longitude":32.85427,"country_code":"TR","country":"Türkiye"}]})"},
        };
    }

    void report()
    {
        setSource("openmeteo|41.0138|28.9497|İstanbul", "temperatureUnit=1\n");
        const Result r = run();
        QCOMPARE(r.code, 0);
        const QJsonObject w = QJsonDocument::fromJson(r.out).object();
        QCOMPARE(w[u"place"_s].toString(), u"İstanbul"_s);
        QCOMPARE(w[u"temperature"_s].toDouble(), 39.2);
        QCOMPARE(m_requests.size(), 1);
        QVERIFY(m_requests.first().contains("latitude=41.0138&longitude=28.9497"));
    }

    void legacySourceIsLookedUp()
    {
        const QByteArray source = "bbcukmet|weather|Ankara, Turkey, TR|323786";
        setSource(source);
        const Result r = run();
        QCOMPARE(r.code, 0);
        QCOMPARE(QJsonDocument::fromJson(r.out)[u"place"_s].toString(), u"Ankara"_s);
        QCOMPARE(m_requests.size(), 2);
        QVERIFY(m_requests.at(0).contains("name=Ankara&"));
        QVERIFY(m_requests.at(1).contains("latitude=39.9199&"));
        QFile file(rorc());
        QVERIFY(file.open(QIODevice::ReadOnly));
        QVERIFY(file.readAll().contains(source));

        m_answers["/v1/search"] = "{}";
        QCOMPARE(run().code, 2);
    }

    void notConfigured()
    {
        QCOMPARE(run().code, 2);
        setSource("openmeteo|x|y|Ankara");
        const Result r = run();
        QCOMPARE(r.code, 2);
        QVERIFY(r.out.isEmpty());
        QVERIFY(m_requests.isEmpty());
    }

    void failures()
    {
        setSource("openmeteo|41.0138|28.9497|İstanbul");
        for (const QByteArray &body : {QByteArray(), QByteArray("{}"), QByteArray("{\"current\":")}) {
            m_answers["/v1/forecast"] = body;
            const Result r = run();
            QCOMPARE(r.code, 1);
            QVERIFY(r.out.isEmpty());
            QVERIFY(!r.err.isEmpty());
        }
        // Bağlantı kurulamıyor.
        QCOMPARE(run({}, u"http://127.0.0.1:1"_s).code, 1);
        QCOMPARE(run({u"--search"_s, u"ankara"_s}, u"http://127.0.0.1:1"_s).code, 1);
    }

    void timeout()
    {
        setSource("openmeteo|41.0138|28.9497|İstanbul");
        // Bağlantıyı alıp hiç yanıt vermeyen sunucu.
        QTcpServer silent;
        QVERIFY(silent.listen(QHostAddress::LocalHost));
        QCOMPARE(run({}, u"http://127.0.0.1:%1"_s.arg(silent.serverPort())).code, 1);
    }

    void search()
    {
        const Result r = run({u"--search"_s, u"ankara"_s});
        QCOMPARE(r.code, 0);
        const QJsonArray list = QJsonDocument::fromJson(r.out).array();
        QCOMPARE(list.size(), 2);
        QCOMPARE(list.at(1)[u"source"_s].toString(), u"openmeteo|39.9199|32.8543|Ankara, Türkiye"_s);
        m_answers["/v1/search"] = "{\"generationtime_ms\":0.1}";
        QCOMPARE(run({u"--search"_s, u"xyzzy"_s}).out.trimmed(), "[]");
        QCOMPARE(run({u"--search"_s, u" "_s}).out.trimmed(), "[]");
    }
};

QTEST_GUILESS_MAIN(WeatherCliTest)

#include "weatherclitest.moc"
