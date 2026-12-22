# SPDX-License-Identifier: GPL-3.0-or-later
# Ro Pulse: Rust adası + C++ hava yardımcısı + Sistem Ayarları sayfası.
# Kaynak: Source0 depo arşivi, Source1 `cargo vendor` çıktısı (derleme ağsızdır).

# Rust ikilisi profilde zaten soyuluyor; ayrı debuginfo paketi üretilmez.
%global debug_package %{nil}

Name:           ro-pulse
Version:        %{?ro_version}%{!?ro_version:0.1.10}
Release:        1%{?dist}
Summary:        Live island at the top of the screen for Ro-ASD
# Pulse GPL-3.0-or-later; gömülü Rust kitaplıkları çoğunlukla MIT ya da Apache-2.0 (bkz. vendor/*/LICENSE*).
License:        GPL-3.0-or-later AND MIT AND Apache-2.0 AND BSD-3-Clause AND ISC AND Unicode-3.0 AND Zlib
URL:            https://github.com/Project-Ro-ASD/Ro-Pulse
Source0:        %{name}-%{version}.tar.gz
Source1:        %{name}-%{version}-vendor.tar.xz

ExclusiveArch:  x86_64

BuildRequires:  cargo
BuildRequires:  rust >= 1.99
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  cmake
BuildRequires:  ninja-build
BuildRequires:  extra-cmake-modules
BuildRequires:  gettext
BuildRequires:  systemd-rpm-macros
BuildRequires:  desktop-file-utils
BuildRequires:  cmake(Qt6Core)
BuildRequires:  cmake(Qt6DBus)
BuildRequires:  cmake(Qt6Network)
BuildRequires:  cmake(Qt6Qml)
BuildRequires:  cmake(Qt6Quick)
BuildRequires:  cmake(KF6Config)
BuildRequires:  cmake(KF6CoreAddons)
BuildRequires:  cmake(KF6I18n)
BuildRequires:  cmake(KF6KCMUtils)

# Rune bunları çalışma anında dlopen ile yükler; otomatik bağımlılık çıkmaz.
Requires:       libxkbcommon
Requires:       libwayland-client
Requires:       vulkan-loader
# GPU'suz makinelerde (VM) yazılımsal Vulkan.
Recommends:     mesa-vulkan-drivers
# Göstergeler, bildirim sunucusu ve Klipper Plasma'dan gelir.
Requires:       plasma-workspace
Recommends:     bluez
Requires:       plasma-systemsettings

%description
Ro Pulse shows the playing media, volume and brightness changes, notifications,
clipboard history, weather, a timer and Bluetooth devices in one small island at
the top centre of the screen. It grows when something happens and shrinks back
when it is done. Includes the System Settings page (Appearance & Style > Ro Pulse)
and the ro-pulse-weather helper that reads the forecast from Open-Meteo.

%prep
%autosetup -n %{name}-%{version}
tar -xJf %{SOURCE1}
mkdir -p .cargo
cp vendor-config.toml .cargo/config.toml

%build
export CARGO_HOME="$PWD/.cargo-home"
# Fedora'nın Rust bayrakları tam hata ayıklama bilgisi ister; Rune ile bağlama adımı bellekte çok büyüyor
# (konteynerde OOM). debuginfo paketi üretilmediğinden kapatılır.
export RUSTFLAGS="-Copt-level=3 -Cdebuginfo=0 -Cforce-frame-pointers=yes"
export CARGO_BUILD_JOBS=4
cargo build --release --offline --frozen -p pulse-ui
for part in helpers/weather kcm; do
    cmake -S "$part" -B "build/$part" -G Ninja \
        -DCMAKE_BUILD_TYPE=RelWithDebInfo \
        -DCMAKE_INSTALL_PREFIX=%{_prefix} \
        -DBUILD_TESTING=OFF
    cmake --build "build/$part"
done

%check
export CARGO_HOME="$PWD/.cargo-home"
export RUSTFLAGS="-Copt-level=3 -Cdebuginfo=0 -Cforce-frame-pointers=yes"
cargo test --release --offline --frozen -p pulse-core -p pulse-sources
desktop-file-validate data/org.projectro.Pulse.desktop

%install
install -Dm0755 target/release/ro-pulse %{buildroot}%{_bindir}/ro-pulse
for part in helpers/weather kcm; do
    DESTDIR=%{buildroot} cmake --install "build/$part"
done
install -Dm0644 data/org.projectro.Pulse.desktop %{buildroot}%{_datadir}/applications/org.projectro.Pulse.desktop
install -Dm0644 data/icons/hicolor/scalable/apps/org.projectro.Pulse.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/org.projectro.Pulse.svg
install -Dm0644 data/ro-pulse.service %{buildroot}%{_userunitdir}/ro-pulse.service
install -Dm0644 data/80-ro-pulse.preset %{buildroot}%{_userpresetdir}/80-ro-pulse.preset
install -Dm0644 kwin/ro-pulse-covered/metadata.json %{buildroot}%{_datadir}/kwin/scripts/ro-pulse-covered/metadata.json
install -Dm0644 kwin/ro-pulse-covered/contents/code/main.js %{buildroot}%{_datadir}/kwin/scripts/ro-pulse-covered/contents/code/main.js
%find_lang kcm_ro_pulse
%find_lang ro-pulse-weather

%post
%systemd_user_post ro-pulse.service

%preun
%systemd_user_preun ro-pulse.service

%postun
%systemd_user_postun_with_restart ro-pulse.service

%files -f kcm_ro_pulse.lang -f ro-pulse-weather.lang
%license LICENSES/GPL-3.0-or-later.txt
%doc README.md docs/ARCHITECTURE.md docs/CONFIG.md docs/MEASUREMENTS.md
%{_bindir}/ro-pulse
%{_bindir}/ro-pulse-weather
%{_qt6_plugindir}/plasma/kcms/systemsettings/kcm_ro_pulse.so
%{_datadir}/applications/org.projectro.Pulse.desktop
%{_datadir}/applications/kcm_ro_pulse.desktop
%{_datadir}/icons/hicolor/scalable/apps/org.projectro.Pulse.svg
%{_userunitdir}/ro-pulse.service
%{_userpresetdir}/80-ro-pulse.preset
%{_datadir}/kwin/scripts/ro-pulse-covered/

%changelog
* Tue Dec 22 2026 minitheguitarist - 0.1.10-1
- Hava raporu Open-Meteo'dan gelir; Sistem Ayarları'nda ve hava bileşeninde seçilen konum
  artık tanınır. Eski kaynaktan kalan konum adıyla bulunur.
- Konum ya da birim değişince eski rapor önbellekten gösterilmez.

* Tue Dec 22 2026 Hasan Hüseyin Öksüz <94225245+Hynkzz@users.noreply.github.com> - 0.1.9-1
- İngilizce oturumda metinler artık İngilizce; Türkçe oturumda Türkçe kalır.
- Ayar sayfası 1,5x ve 2x ölçekte pencereye sığar.

* Tue Dec 22 2026 Hasan Hüseyin Öksüz <94225245+Hynkzz@users.noreply.github.com> - 0.1.8-1
- Art arda çok sayıda sinyal gelince ada artık kilitlenmez (pano, müzik, Bluetooth).
- Çok büyük albüm kapağı ve çok uzun pano metni belleği şişirmez.

* Tue Dec 22 2026 Hasan Hüseyin Öksüz <94225245+Hynkzz@users.noreply.github.com> - 0.1.7-1
- Ada basılı tutulup üst ya da alt kenara ve başka ekrana taşınabilir; yeri hatırlanır.
- Ayarlara alt kenar konumları ve "Yeri sıfırla" eklendi.
- Sol ve sağ konum artık gerçekten köşede durur.
- Boyut ayarı adanın kendisini de büyütür ve küçültür.

* Tue Dec 22 2026 minitheguitarist - 0.1.6-1
- Müzik çubuğu tıklanıp sürüklenerek sarılır; süre bilinmiyorsa bunu yazar.
- nouveau sürücüsünde harfler CPU'da çizilir (parçalı harfler).
- ASCII olmayan simge adı adayı çökertmez.

* Tue Dec 22 2026 minitheguitarist - 0.1.5-1
- Müzik görünümü yeni parçada kısa görünür ve küçülür; parçayı hep göstermek için
  Sistem Ayarları'nda "Müzik çalarken" seçeneği var.
- Ada birincil ekranda kalır; tam ekrandan dönünce başka ekrana atlamaz.
- Ekran kapanıp açılınca ya da çıkarılıp takılınca ada geri gelir.

* Sun Dec 20 2026 minitheguitarist - 0.1.4-1
- Pulse'un kendi simgesi (org.projectro.Pulse): uygulama girdisi ve Sistem Ayarları
  sayfası bildirimlerin çanı yerine nabız çizgili adayı gösteriyor.

* Sat Dec 19 2026 minitheguitarist - 0.1.3-1
- Vurgu rengi varsayılan olarak sistemin vurgusu; vurgu değişince ada da hemen değişir.
- Ekranı kaplayan pencerede ada gizlenince kalan çizgi ayarlanabilir süre (öntanımlı 10 sn)
  sonra tamamen kalkar; yeni olayda ada geri gelir.
- Açık adanın çevresinde görünmez pay: içindeki imleç ve tıklama kapatmaz, dışına tıklamak
  kapatır; imleç çıkınca küçülme 1,5 sn sonra.
- Tarayıcıdaki videolarda (YouTube) ileri/geri çalışır.

* Sat Dec 19 2026 minitheguitarist - 0.1.2-1
- Kilit ekranı için durum D-Bus'ta (org.ro.Pulse özellikleri, Snapshot, StateChanged) ve
  PlayPause, Next, Previous, TimerToggle, DismissPopup yöntemleri.
- Kontrol Merkezi kaydırıcısıyla değişen parlaklık da adada gösterilir.
- Açılır pencere kapanınca odak geri gelmese de büyütülmüş pencerede ada çizgiye çekilir.

* Sat Dec 19 2026 minitheguitarist - 0.1.1-1
- 0.1.0 ile aynı içerik; ilk release iş akışı yayımlanmış release sanıp durmuştu.

* Fri Dec 18 2026 minitheguitarist - 0.1.0-1
- İlk sürüm: ada, KDE veri kaynakları, hava yardımcısı ve Sistem Ayarları sayfası.
