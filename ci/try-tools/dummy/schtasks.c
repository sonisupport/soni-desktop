/* Wine's schtasks.exe cannot switch a task on or off. This one can do just that, for the tries.
   schtasks /Change /TN <name> /DISABLE|/ENABLE, schtasks /Query /TN <name> */
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>

int wmain(int n, wchar_t **v)
{
    static wchar_t text[65536], after[65536];
    wchar_t path[1024], *at;
    const wchar_t *old, *new;
    FILE *file;
    size_t length;
    if (n < 4 || _wcsicmp(v[2], L"/TN")) return 1;
    swprintf(path, 1024, L"C:\\windows\\system32\\tasks\\%ls", v[3]);
    if (!(file = _wfopen(path, L"rb"))) return 1;
    length = fread(text, 2, 65535, file);
    fclose(file);
    text[length] = 0;
    if (!_wcsicmp(v[1], L"/Query")) return 0;
    if (n < 5 || _wcsicmp(v[1], L"/Change")) return 1;
    old = _wcsicmp(v[4], L"/DISABLE") ? L"<Enabled>false" : L"<Enabled>true";
    new = _wcsicmp(v[4], L"/DISABLE") ? L"<Enabled>true" : L"<Enabled>false";
    if (!(at = wcsstr(text, old))) return 0;
    wcsncpy(after, text, at - text);
    wcscat(after, new);
    wcscat(after, at + wcslen(old));
    if (!(file = _wfopen(path, L"wb"))) return 1;
    fwrite(after, 2, wcslen(after), file);
    fclose(file);
    return 0;
}
