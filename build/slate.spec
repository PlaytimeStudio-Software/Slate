# Built by build/linux-rpm.sh from a release binary that is already compiled and stripped.
%global debug_package %{nil}
%global __os_install_post %{nil}

Name:           slate
Version:        %{slate_version}
Release:        1
Summary:        Slate screenwriting studio
License:        LicenseRef-Proprietary
URL:            https://playtime.studio
ExclusiveArch:  x86_64
# The window, OpenGL and keyboard libraries are opened at run time, so rpmbuild cannot find them on its own.
Requires:       libEGL.so.1()(64bit)
Requires:       libwayland-client.so.0()(64bit)
Requires:       libwayland-egl.so.1()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libxkbcommon-x11.so.0()(64bit)
Requires:       libX11.so.6()(64bit)
Requires:       libX11-xcb.so.1()(64bit)
Requires:       libXcursor.so.1()(64bit)
Requires:       libXi.so.6()(64bit)
Requires:       libdbus-1.so.3()(64bit)
Requires:       fontconfig
Requires:       polkit
Requires:       speech-dispatcher-utils

%description
Playtime Studio's screenwriting application. It lays scripts out on
industry-standard pages as you type, reads and writes Final Draft and
Fountain files, and exports PDF.

%install
install -Dm755 %{slate_root}/target/release/slate %{buildroot}/usr/lib64/slate/slate
install -Dm644 %{slate_root}/build/license.txt %{buildroot}/usr/lib64/slate/license.txt
install -d %{buildroot}/usr/lib64/slate/dictionaries
install -m644 %{slate_root}/crates/slate-app/dictionaries/* %{buildroot}/usr/lib64/slate/dictionaries/
install -d %{buildroot}/usr/bin
ln -s ../lib64/slate/slate %{buildroot}/usr/bin/slate
install -Dm644 %{slate_root}/build/slate.desktop %{buildroot}/usr/share/applications/slate.desktop
install -Dm644 %{slate_root}/build/slate-mime.xml %{buildroot}/usr/share/mime/packages/slate.xml
install -Dm644 %{slate_root}/crates/slate-app/assets/logo-256.png %{buildroot}/usr/share/icons/hicolor/256x256/apps/slate.png

%files
/usr/lib64/slate
/usr/bin/slate
/usr/share/applications/slate.desktop
/usr/share/mime/packages/slate.xml
/usr/share/icons/hicolor/256x256/apps/slate.png
