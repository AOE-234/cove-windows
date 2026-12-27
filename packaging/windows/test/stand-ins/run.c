/* Stands in for a Mac command the tests call: pdftk.exe runs pdftk.py beside it
   with the same words, and gives back what it gave. */
#include <windows.h>
#include <wchar.h>

int wmain(void) {
    static wchar_t self[4096], line[32768];
    DWORD length = GetModuleFileNameW(NULL, self, 4096);
    if (!length || length >= 4096) return 127;
    wchar_t *dot = wcsrchr(self, L'.');
    if (dot) *dot = 0;
    /* The words after the program's own name, exactly as they were given. */
    const wchar_t *rest = GetCommandLineW();
    if (*rest == L'"') {
        rest = wcschr(rest + 1, L'"');
        rest = rest ? rest + 1 : L"";
    } else {
        while (*rest && *rest != L' ') rest++;
    }
    int written = _snwprintf(line, 32768, L"python -I \"%ls.py\"%ls", self, rest);
    if (written < 0 || written >= 32768) return 127;
    line[written] = 0;
    STARTUPINFOW start = {.cb = sizeof start};
    GetStartupInfoW(&start);
    PROCESS_INFORMATION child;
    if (!CreateProcessW(NULL, line, NULL, NULL, TRUE, 0, NULL, NULL, &start, &child)) return 127;
    WaitForSingleObject(child.hProcess, INFINITE);
    DWORD code = 1;
    GetExitCodeProcess(child.hProcess, &code);
    CloseHandle(child.hThread);
    CloseHandle(child.hProcess);
    return (int)code;
}
