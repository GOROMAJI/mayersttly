# Подпись MayerSttly для Windows

Для Authenticode нужен сертификат с назначением Code Signing. Закажите сертификат подписи кода у доверенного удостоверяющего центра с проверкой личности или организации. Выберите доступный по требованиям центра вариант, например OV или EV. Сертификат сайта TLS для этой цели не подходит. Подготовьте защищённое устройство или предоставленный центром сервис подписи. Не помещайте ключ, PIN, пароли и файлы PFX в репозиторий.

## Интеграция в build.ps1

Установите SignTool из Windows SDK. Пример рассчитан на сертификат в CurrentUser/My с доступом к закрытому ключу через провайдера Windows. Укажите проверенный отпечаток в SIGN_CERT_THUMBPRINT и адрес службы меток RFC 3161 от издателя в SIGN_TIMESTAMP_URL. Для облачной подписи используйте инструкции её поставщика.

```powershell
function Set-MayerArtifactSignature([string]$File) {
    if (!$env:SIGN_CERT_THUMBPRINT -or !$env:SIGN_TIMESTAMP_URL) { throw 'Signing parameters missing' }
    & signtool.exe sign /sha1 $env:SIGN_CERT_THUMBPRINT /fd SHA256 /tr $env:SIGN_TIMESTAMP_URL /td SHA256 $File
    if ($LASTEXITCODE -ne 0) { throw "Signing failed for $File" }
    & signtool.exe verify /pa /v $File
    if ($LASTEXITCODE -ne 0) { throw "Verification failed for $File" }
}
```

1. После копирования файлов и изменения значка, перед составлением staging.csv и упаковкой вызвать `Set-MayerArtifactSignature "$staging\velocity_cef.dll"`. Для изменённого собственного загрузчика также проверить права на распространение, подписать его окончательную версию и проверить подпись. Не заменять подписи сторонних библиотек.
2. После успешной компиляции Inno Setup перед Show-Artifact вызвать `Set-MayerArtifactSignature $setup`. Включить ту же подписанную DLL в оба архива. ZIP проверять по SHA-256.
3. Только после подписи пересчитать SHA256SUMS.txt. При ошибке подписи остановить подписываемый выпуск. Проверить скачанные файлы командой `signtool.exe verify /pa /v путь_к_файлу` и сверить издателя.
4. Подпись не гарантирует отсутствия предупреждений SmartScreen. Текущий выпуск остаётся неподписанным.

[Справочник SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool) · [Применение SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/using-signtool-to-sign-a-file)
