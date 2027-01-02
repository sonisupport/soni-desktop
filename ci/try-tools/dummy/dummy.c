/* A stand-in for a remote access tool: it does nothing but wait. For tries in Wine and in a
   throwaway Windows only. dummy.exe                   waits for ever
                           dummy.exe --service        waits as a service
                           dummy.exe --child          starts itself once more, then waits
                           dummy.exe --listen <port>  waits at this port for everybody
                           dummy.exe --inside <port>  the same, only for this computer
                           dummy.exe --talk <address> <port>  connects to there
                           dummy.exe --set <service> <2, 3 or 4>  changes how it starts, and starts it */
#include <winsock2.h>
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static SERVICE_STATUS_HANDLE handle;
static HANDLE over;

static void tell(DWORD state)
{
    SERVICE_STATUS s = { SERVICE_WIN32_OWN_PROCESS, state, 0, 0, 0, 0, 0 };
    if (state == SERVICE_RUNNING) s.dwControlsAccepted = SERVICE_ACCEPT_STOP;
    SetServiceStatus(handle, &s);
}
static void WINAPI control(DWORD what)
{
    if (what == SERVICE_CONTROL_STOP) { tell(SERVICE_STOP_PENDING); SetEvent(over); }
}
static void WINAPI service(DWORD n, LPSTR *words)
{
    over = CreateEventA(NULL, TRUE, FALSE, NULL);
    handle = RegisterServiceCtrlHandlerA("", control);
    tell(SERVICE_RUNNING);
    WaitForSingleObject(over, INFINITE);
    tell(SERVICE_STOPPED);
}
static void use_port(const char *address, int port, int talk)
{
    WSADATA data;
    struct sockaddr_in at = { 0 };
    SOCKET s;
    WSAStartup(MAKEWORD(2, 2), &data);
    s = socket(AF_INET, SOCK_STREAM, 0);
    at.sin_family = AF_INET;
    at.sin_addr.s_addr = inet_addr(address);
    at.sin_port = htons((u_short)port);
    if (talk) {
        connect(s, (struct sockaddr *)&at, sizeof at);
    } else {
        bind(s, (struct sockaddr *)&at, sizeof at);
        listen(s, 5);
    }
}
static int set(const char *words)
{
    char name[64] = { 0 };
    int start = 0;
    SC_HANDLE service;
    sscanf(words, "%63s %d", name, &start);
    service = OpenServiceA(OpenSCManagerA(NULL, NULL, SC_MANAGER_CONNECT), name, SERVICE_CHANGE_CONFIG | SERVICE_START);
    if (!ChangeServiceConfigA(service, SERVICE_NO_CHANGE, start, SERVICE_NO_CHANGE, NULL, NULL, NULL, NULL, NULL, NULL, NULL)) return 1;
    return start == 4 || StartServiceA(service, 0, NULL) ? 0 : 2;
}
int WINAPI WinMain(HINSTANCE me, HINSTANCE before, LPSTR words, int show)
{
    char *at;
    if ((at = strstr(words, "--set "))) return set(at + 6);
    if (strstr(words, "--service")) {
        SERVICE_TABLE_ENTRYA table[] = { { "", service }, { NULL, NULL } };
        StartServiceCtrlDispatcherA(table);
        return 0;
    }
    if (strstr(words, "--child")) {
        char path[MAX_PATH];
        STARTUPINFOA start = { sizeof start };
        PROCESS_INFORMATION child;
        GetModuleFileNameA(NULL, path, MAX_PATH);
        CreateProcessA(path, NULL, NULL, NULL, FALSE, 0, NULL, NULL, &start, &child);
    }
    if ((at = strstr(words, "--listen "))) use_port("0.0.0.0", atoi(at + 9), 0);
    if ((at = strstr(words, "--inside "))) use_port("127.0.0.1", atoi(at + 9), 0);
    if ((at = strstr(words, "--talk "))) {
        char address[32] = { 0 };
        int port = 0;
        sscanf(at + 7, "%31s %d", address, &port);
        use_port(address, port, 1);
    }
    Sleep(INFINITE);
    return 0;
}
