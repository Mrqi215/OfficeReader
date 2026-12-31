#include <windows.h>
#include <stdio.h>

extern unsigned char _binary_office_read_exe_start[];
extern unsigned char _binary_office_read_exe_end[];
extern unsigned char _binary_WebView2Loader_dll_start[];
extern unsigned char _binary_WebView2Loader_dll_end[];

static int write_payload(const wchar_t *path, const unsigned char *start, const unsigned char *end) {
    HANDLE file = CreateFileW(path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) return 0;

    DWORD total = (DWORD)(end - start);
    DWORD written = 0;
    int ok = WriteFile(file, start, total, &written, NULL) && written == total;
    CloseHandle(file);
    return ok;
}

static int make_temp_directory(wchar_t *directory, DWORD directory_size) {
    wchar_t temp_path[MAX_PATH];
    DWORD length = GetTempPathW(MAX_PATH, temp_path);
    if (length == 0 || length >= MAX_PATH) return 0;

    DWORD process_id = GetCurrentProcessId();
    DWORD tick = GetTickCount();
    for (DWORD attempt = 0; attempt < 16; ++attempt) {
        wchar_t candidate[MAX_PATH];
        wsprintfW(candidate, L"%sOfficeReader-%lu-%lu", temp_path, process_id, tick + attempt);
        if (CreateDirectoryW(candidate, NULL)) {
            lstrcpynW(directory, candidate, directory_size);
            directory[directory_size - 1] = L'\0';
            return 1;
        }
        if (GetLastError() != ERROR_ALREADY_EXISTS) return 0;
    }
    return 0;
}

static void show_win32_error(const wchar_t *message, DWORD error_code) {
    wchar_t detail[256] = {0};
    FormatMessageW(FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS, NULL, error_code, 0, detail, 256, NULL);
    wchar_t full_message[640];
    wsprintfW(full_message, L"%s\n错误代码：%lu\n%s", message, error_code, detail);
    MessageBoxW(NULL, full_message, L"Office Reader", MB_ICONERROR);
}

static void remove_temp_directory(const wchar_t *directory, const wchar_t *executable, const wchar_t *loader) {
    DeleteFileW(executable);
    DeleteFileW(loader);
    RemoveDirectoryW(directory);
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, PWSTR command_line, int show_command) {
    (void)instance;
    (void)previous;
    (void)command_line;
    (void)show_command;

    wchar_t portable_path[MAX_PATH];
    wchar_t portable_pid[24];
    DWORD portable_path_length = GetModuleFileNameW(NULL, portable_path, MAX_PATH);
    if (portable_path_length == 0 || portable_path_length >= MAX_PATH) {
        MessageBoxW(NULL, L"无法读取 OfficeReader.exe 的位置。", L"Office Reader", MB_ICONERROR);
        return 1;
    }
    wsprintfW(portable_pid, L"%lu", GetCurrentProcessId());
    SetEnvironmentVariableW(L"OFFICE_READER_PORTABLE_PATH", portable_path);
    SetEnvironmentVariableW(L"OFFICE_READER_PORTABLE_PID", portable_pid);

    wchar_t temp_directory[MAX_PATH];
    wchar_t executable[MAX_PATH];
    wchar_t loader[MAX_PATH];
    if (!make_temp_directory(temp_directory, MAX_PATH)) {
        MessageBoxW(NULL, L"无法创建 Office Reader 临时运行目录。", L"Office Reader", MB_ICONERROR);
        return 1;
    }

    lstrcpyW(executable, temp_directory);
    lstrcatW(executable, L"\\office-read.exe");
    lstrcpyW(loader, temp_directory);
    lstrcatW(loader, L"\\WebView2Loader.dll");

    if (!write_payload(executable, _binary_office_read_exe_start, _binary_office_read_exe_end)) {
        show_win32_error(L"无法写入 Office Reader 主程序。", GetLastError());
        remove_temp_directory(temp_directory, executable, loader);
        return 1;
    }
    if (!write_payload(loader, _binary_WebView2Loader_dll_start, _binary_WebView2Loader_dll_end)) {
        show_win32_error(L"无法写入 WebView2Loader.dll。", GetLastError());
        remove_temp_directory(temp_directory, executable, loader);
        return 1;
    }

    STARTUPINFOW startup = {0};
    PROCESS_INFORMATION process = {0};
    startup.cb = sizeof(startup);
    if (!CreateProcessW(executable, NULL, NULL, NULL, FALSE, 0, NULL, temp_directory, &startup, &process)) {
        MessageBoxW(NULL, L"无法启动 Office Reader。", L"Office Reader", MB_ICONERROR);
        remove_temp_directory(temp_directory, executable, loader);
        return 1;
    }
    // Pass the launcher's foreground permission to the actual UI process.
    AllowSetForegroundWindow(process.dwProcessId);
    CloseHandle(process.hThread);
    WaitForSingleObject(process.hProcess, INFINITE);
    CloseHandle(process.hProcess);
    remove_temp_directory(temp_directory, executable, loader);
    return 0;
}
