# Con --define "llave ARCHIVO" incluye la llave pública y Fedora exige la firma desde ahí.
# Empaca el programa ya compilado. Uso: rpmbuild -bb --define "raiz $PWD" --define "version_app X.Y.Z" empaque/rumbix.spec
%global debug_package %{nil}
Name:           rumbix
Version:        %{version_app}
Release:        1
Summary:        Mezcla la música de tu fiesta sola, con hora loca
License:        LicenseRef-Rumbix
URL:            https://github.com/softwarelab7/Rumbix
Requires:       hicolor-icon-theme
Recommends:     curl polkit

%description
Rumbix analiza tus canciones, escoge la que mejor pega con la que suena y las
mezcla sola. Incluye una hora loca con su propia lista o carpeta. El paquete
agrega su fuente de actualizaciones para que lleguen con las del sistema.

%install
install -Dm755 %{raiz}/target/release/ventana %{buildroot}%{_bindir}/rumbix
install -Dm644 %{raiz}/empaque/rumbix.desktop %{buildroot}%{_datadir}/applications/rumbix.desktop
install -Dm644 %{raiz}/marca/icono.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/rumbix.svg
for t in 48 128 256 512; do
  install -Dm644 %{raiz}/marca/png/icono-$t.png %{buildroot}%{_datadir}/icons/hicolor/${t}x${t}/apps/rumbix.png
done
install -Dm644 %{raiz}/empaque/rumbix.repo %{buildroot}%{_sysconfdir}/yum.repos.d/rumbix.repo

%if 0%{?llave:1}
install -Dm644 %{llave} %{buildroot}%{_sysconfdir}/pki/rpm-gpg/RPM-GPG-KEY-rumbix
sed -i 's|^gpgcheck=0|gpgcheck=1\ngpgkey=file:///etc/pki/rpm-gpg/RPM-GPG-KEY-rumbix|' %{buildroot}%{_sysconfdir}/yum.repos.d/rumbix.repo
%endif

%files
%if 0%{?llave:1}
%{_sysconfdir}/pki/rpm-gpg/RPM-GPG-KEY-rumbix
%endif
%{_bindir}/rumbix
%{_datadir}/applications/rumbix.desktop
%{_datadir}/icons/hicolor/*/apps/rumbix.*
%config(noreplace) %{_sysconfdir}/yum.repos.d/rumbix.repo
