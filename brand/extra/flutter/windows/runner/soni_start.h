// One clear message when Windows refuses a part of the app.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
//
// A missing or blocked file makes Windows show error boxes of its own, one for
// each file, before the program can say anything. So the window and its plugins
// are loaded here, with those boxes off. windows/CMakeLists.txt sees to it that
// they are not needed earlier.
#ifndef RUNNER_SONI_START_H_
#define RUNNER_SONI_START_H_

#include <windows.h>

#include <sstream>
#include <string>

namespace soni {

inline void NoErrorBoxes() {
  ::SetErrorMode(::GetErrorMode() | SEM_FAILCRITICALERRORS);
}

inline bool StartsWith(const wchar_t* command_line, const wchar_t* word) {
  return std::wstring(command_line ? command_line : L"").rfind(word, 0) == 0;
}

// Not for the background service: nobody would see the message.
inline bool OpenedByPerson(const wchar_t* command_line) {
  return !command_line || !*command_line || StartsWith(command_line, L"--install");
}

inline void SayCannotStart(const std::wstring& part, DWORD error) {
  const std::wstring text =
      L"Soni Desktop cannot start. This part of it is missing or is blocked on "
      L"this computer:\n\n" +
      part + L" (Windows error " + std::to_wstring(error) +
      L")\n\nOpen Soni Desktop Troubleshooter from the Start menu, or tell your "
      L"Soni Desktop administrator.";
  ::MessageBoxW(nullptr, text.c_str(), L"Soni Desktop",
                MB_OK | MB_ICONWARNING | MB_SETFOREGROUND);
}

// One plugin needs others. When Windows refuses one of those, the plugin that
// needs it fails too, and only with "not found". So every file is opened once
// more on its own, without the files it needs, to name the right one.
inline void FindRefusedPart(const std::wstring& folder, std::wstring* part,
                            DWORD* error) {
  std::wistringstream parts(WINDOW_PARTS);
  std::wstring one;
  while (std::getline(parts, one, L'/')) {
    const HMODULE file = ::LoadLibraryExW((folder + one).c_str(), nullptr,
                                          DONT_RESOLVE_DLL_REFERENCES);
    if (!file) {
      *error = ::GetLastError();
      *part = one;
      return;
    }
    ::FreeLibrary(file);
  }
}

// By now the core has told Windows to look for files in its own system folder
// only, which keeps planted files out. One plugin needs others from the folder
// of the app, so that folder is named here for each of them.
inline bool LoadPart(const std::wstring& file) {
  return ::LoadLibraryExW(file.c_str(), nullptr,
                          LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR |
                              LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) != nullptr;
}

// WINDOW_PARTS comes from windows/CMakeLists.txt: file names with "/" between.
inline bool LoadWindowParts(bool say) {
  std::wstring folder(32768, L'\0');
  folder.resize(::GetModuleFileNameW(nullptr, &folder[0],
                                     static_cast<DWORD>(folder.size())));
  folder.resize(folder.find_last_of(L'\\') + 1);
  std::wistringstream parts(WINDOW_PARTS);
  std::wstring part;
  while (std::getline(parts, part, L'/')) {
    if (!LoadPart(folder + part)) {
      DWORD error = ::GetLastError();
      if (say) {
        FindRefusedPart(folder, &part, &error);
        SayCannotStart(part, error);
      }
      return false;
    }
  }
  return true;
}

}  // namespace soni

#endif  // RUNNER_SONI_START_H_
