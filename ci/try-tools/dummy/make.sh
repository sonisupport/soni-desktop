#!/bin/bash
# make.sh <folder>: dummies that say the same about themselves as some well-known programs.
# On Linux with gcc for Windows, and in Git Bash on a cloud computer.
set -e
mkdir -p "$1"; out=$(cd "$1" && pwd); cd "$(dirname "$0")"; t=$(mktemp -d)
cc=x86_64-w64-mingw32-gcc; rc=x86_64-w64-mingw32-windres; command -v $cc >/dev/null || cc=gcc; command -v $rc >/dev/null || rc=windres
one() { # file, maker, product, description, original name, version
  sed -e "s/@MAKER@/$2/" -e "s/@PRODUCT@/$3/" -e "s/@DESCRIPTION@/$4/" -e "s/@ORIGINAL@/$5/" -e "s/@VERSION@/$6/" -e '/"CompanyName", ""/d' > $t/r.rc <<'R'
#include <windows.h>
1 VERSIONINFO
FILEVERSION 1,0,0,0
BEGIN
  BLOCK "StringFileInfo" BEGIN BLOCK "040904b0" BEGIN
    VALUE "CompanyName", "@MAKER@"
    VALUE "ProductName", "@PRODUCT@"
    VALUE "FileDescription", "@DESCRIPTION@"
    VALUE "OriginalFilename", "@ORIGINAL@"
    VALUE "ProductVersion", "@VERSION@"
  END END
  BLOCK "VarFileInfo" BEGIN VALUE "Translation", 0x409, 1200 END
END
R
  $rc $t/r.rc $t/r.o && $cc -O1 -s -mwindows -o "$out/$1" dummy.c $t/r.o -lws2_32
}
one AnyDesk.exe 'AnyDesk Software GmbH' 'AnyDesk' 'AnyDesk' '' '9.0.4' &&
one TeamViewer.exe 'TeamViewer Germany GmbH' 'TeamViewer' 'TeamViewer' 'TeamViewer.exe' '15.61.3' &&
one tvnserver.exe 'GlavSoft LLC.' 'TightVNC' 'TightVNC Server' 'tvnserver.exe' '2.8.85' &&
one Harmless.exe 'Some Company' 'Some Tool' 'Does nothing at all' 'harmless.exe' '1.2' &&
one Acme.exe 'Acme Inc.' 'Acme Remote Support' 'Acme' 'acme.exe' '3' &&
one SoniDesktop.exe 'Soni Interiors' 'Soni Desktop' 'Soni Desktop' 'sonidesktop.exe' '1.6.2' &&
one Installer.exe '' 'Soni Desktop' 'Soni Desktop' 'sonidesktop.exe' '1.6.1' && # The one of 1.6.1 names no maker.
$cc -O1 -s -municode -o "$out/schtasks.exe" schtasks.c
rm -rf $t; ls -l "$out" | awk '{print $5, $9}'
