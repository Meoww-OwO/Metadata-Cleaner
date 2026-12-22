Name: metaclean
Version: @VERSION@
Release: 1
Summary: Remove metadata from images, media files, and PDF documents
License: MIT
URL: https://github.com/Meoww-OwO/Metadata-Cleaner
BuildArch: x86_64
AutoReqProv: no

%description
Metaclean is a native desktop application that removes metadata from images, media files, and PDF documents. It is built with Rust and GPUI and ships as a single self-contained binary.

%prep

%build

%install
install -Dm755 %{_sourcedir}/metaclean %{buildroot}%{_bindir}/metaclean
install -Dm644 %{_sourcedir}/metaclean.desktop %{buildroot}%{_datadir}/applications/metaclean.desktop
install -Dm644 %{_sourcedir}/metaclean.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/metaclean.png

%files
%{_bindir}/metaclean
%{_datadir}/applications/metaclean.desktop
%{_datadir}/icons/hicolor/256x256/apps/metaclean.png

%changelog
* Tue Dec 22 2026 Metaclean <noreply@metaclean.local> - @VERSION@-1
- Initial release
